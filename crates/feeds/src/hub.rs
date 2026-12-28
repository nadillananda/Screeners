//! Live candle streams over one shared WebSocket per exchange.
//!
//! Streams are opened on demand and reference counted: the first viewer
//! subscribes a stream upstream and the last one to leave unsubscribes it.
//! Viewers receive updates through a broadcast channel. What differs between
//! exchanges (URL, stream names, control messages, payload format, keepalive)
//! lives behind [`StreamProtocol`].

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use screeners_core::{Candle, Interval};
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::time::{Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::{Backoff, ErrorChain, FeedError};

/// Most exchanges accept about five control messages per second; one batch
/// per tick stays under that.
const CONTROL_TICK: Duration = Duration::from_millis(250);
const CHANNEL_CAPACITY: usize = 64;

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// How to talk to one exchange's live candle stream.
pub trait StreamProtocol: Send + Sync + 'static {
    /// Full WebSocket URL.
    fn url(&self) -> String;
    /// Key for one pair and timeframe. `parse` must return the same key.
    fn stream_name(&self, native: &str, interval: Interval) -> String;
    /// Messages that subscribe (or unsubscribe) these streams.
    fn control(&self, subscribe: bool, names: &[String], id: u64) -> Vec<String>;
    /// Most stream names one control message may carry.
    fn batch(&self) -> usize {
        50
    }
    /// Candle updates in one text frame, as (stream name, candle, closed).
    fn parse(&self, text: &str) -> Vec<(String, Candle, bool)>;
    /// An application-level ping and how often to send it, when the
    /// exchange closes quiet connections.
    fn keepalive(&self) -> Option<(Duration, String)> {
        None
    }
    /// The newest REST candle of a stream, fetched at `as_of_ms`. Exchanges
    /// whose live bars are built from trades use it for the part of the bar
    /// that traded before the stream was watched. Returns updates to send
    /// right away.
    fn seed(&self, _name: &str, _candle: Candle, _as_of_ms: i64) -> Vec<(String, Candle, bool)> {
        Vec::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HubEvent {
    Candle {
        candle: Candle,
        closed: bool,
    },
    /// The upstream connection came back after a drop. Bars may have been
    /// missed, so viewers should reload recent history.
    Reconnected,
}

/// A live subscription. Dropping it releases the stream.
pub struct KlineWatch {
    pub events: broadcast::Receiver<HubEvent>,
    _release: Release,
}

struct Release {
    name: String,
    cmds: mpsc::UnboundedSender<Cmd>,
}

impl Drop for Release {
    fn drop(&mut self) {
        // The hub may already be gone during shutdown; nothing to do then.
        let _ = self.cmds.send(Cmd::Release(std::mem::take(&mut self.name)));
    }
}

enum Cmd {
    Watch { name: String, reply: oneshot::Sender<Option<broadcast::Receiver<HubEvent>>> },
    Release(String),
    Seed { name: String, candle: Candle, as_of_ms: i64 },
}

/// Handle to a hub task. Cheap to clone. The task stops when every handle
/// and watch is gone.
#[derive(Clone)]
pub struct KlineHub {
    cmds: mpsc::UnboundedSender<Cmd>,
    protocol: Arc<dyn StreamProtocol>,
}

impl KlineHub {
    /// Starts a hub that allows at most `max_streams` streams at once.
    pub fn spawn(protocol: Arc<dyn StreamProtocol>, max_streams: usize) -> Self {
        let (cmds, rx) = mpsc::unbounded_channel();
        tokio::spawn(run(Arc::clone(&protocol), max_streams, rx));
        Self { cmds, protocol }
    }

    /// Returns `None` when the hub is full or has stopped.
    pub async fn watch(&self, native: &str, interval: Interval) -> Option<KlineWatch> {
        let name = self.protocol.stream_name(native, interval);
        let (reply, rx) = oneshot::channel();
        self.cmds.send(Cmd::Watch { name: name.clone(), reply }).ok()?;
        let events = rx.await.ok()??;
        Some(KlineWatch { events, _release: Release { name, cmds: self.cmds.clone() } })
    }

    /// Hands the newest REST candle of a stream to the protocol (see
    /// [`StreamProtocol::seed`]). `as_of_ms` is when the request was sent.
    pub fn seed(&self, native: &str, interval: Interval, candle: Candle, as_of_ms: i64) {
        let name = self.protocol.stream_name(native, interval);
        // A stopped hub has nobody to tell.
        let _ = self.cmds.send(Cmd::Seed { name, candle, as_of_ms });
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Control {
    Subscribe(String),
    Unsubscribe(String),
}

/// Who watches what, and which control messages still have to go upstream.
/// No I/O here, so it can be tested directly.
struct Registry {
    max: usize,
    streams: HashMap<String, (broadcast::Sender<HubEvent>, usize)>,
    pending: VecDeque<Control>,
}

impl Registry {
    fn new(max: usize) -> Self {
        Self { max, streams: HashMap::new(), pending: VecDeque::new() }
    }

    fn watch(&mut self, name: String) -> Option<broadcast::Receiver<HubEvent>> {
        if let Some((tx, refs)) = self.streams.get_mut(&name) {
            *refs += 1;
            return Some(tx.subscribe());
        }
        if self.streams.len() >= self.max {
            return None;
        }
        let (tx, rx) = broadcast::channel(CHANNEL_CAPACITY);
        self.queue(Control::Subscribe(name.clone()));
        self.streams.insert(name, (tx, 1));
        Some(rx)
    }

    fn release(&mut self, name: &str) {
        let Some((_, refs)) = self.streams.get_mut(name) else { return };
        *refs -= 1;
        if *refs == 0 {
            self.streams.remove(name);
            self.queue(Control::Unsubscribe(name.to_string()));
        }
    }

    /// Queues a control message. An opposite message still waiting for the
    /// same stream is cancelled instead, so quickly opening and closing a
    /// chart costs nothing upstream.
    fn queue(&mut self, control: Control) {
        let opposite = match &control {
            Control::Subscribe(n) => Control::Unsubscribe(n.clone()),
            Control::Unsubscribe(n) => Control::Subscribe(n.clone()),
        };
        match self.pending.iter().position(|p| *p == opposite) {
            Some(i) => {
                self.pending.remove(i);
            }
            None => self.pending.push_back(control),
        }
    }

    /// After a (re)connect everything still watched is subscribed again.
    fn resubscribe_all(&mut self) {
        self.pending = self.streams.keys().cloned().map(Control::Subscribe).collect();
    }

    /// Up to `limit` pending names of the same kind: (subscribe?, names).
    fn next_batch(&mut self, limit: usize) -> Option<(bool, Vec<String>)> {
        let subscribe = matches!(self.pending.front()?, Control::Subscribe(_));
        let mut names = Vec::new();
        while names.len() < limit.max(1) {
            match self.pending.front() {
                Some(Control::Subscribe(n)) if subscribe => names.push(n.clone()),
                Some(Control::Unsubscribe(n)) if !subscribe => names.push(n.clone()),
                _ => break,
            }
            self.pending.pop_front();
        }
        Some((subscribe, names))
    }

    fn publish(&self, name: &str, event: HubEvent) {
        if let Some((tx, _)) = self.streams.get(name) {
            // No receivers left is fine: the release is already on its way.
            let _ = tx.send(event);
        }
    }

    fn publish_all(&self, event: HubEvent) {
        for (tx, _) in self.streams.values() {
            let _ = tx.send(event);
        }
    }
}

async fn run(
    protocol: Arc<dyn StreamProtocol>,
    max: usize,
    mut cmds: mpsc::UnboundedReceiver<Cmd>,
) {
    let url = protocol.url();
    let mut reg = Registry::new(max);
    let mut ws: Option<WsStream> = None;
    let mut backoff = Backoff::default();
    let mut retry_at: Option<Instant> = None;
    let mut connected_before = false;
    let mut next_id: u64 = 1;
    let mut tick = tokio::time::interval(CONTROL_TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let (ping_every, ping_text) = protocol
        .keepalive()
        .map_or((Duration::from_secs(3600), None), |(every, text)| (every, Some(text)));
    let mut ping = tokio::time::interval(ping_every);
    ping.reset();

    loop {
        let wanted = !reg.streams.is_empty();
        if ws.is_none() && wanted && retry_at.is_none_or(|t| t <= Instant::now()) {
            match connect_async(url.as_str()).await {
                Ok((stream, _)) => {
                    ws = Some(stream);
                    reg.resubscribe_all();
                    backoff.reset();
                    retry_at = None;
                    if connected_before {
                        reg.publish_all(HubEvent::Reconnected);
                    }
                    connected_before = true;
                    tracing::info!(%url, streams = reg.streams.len(), "candle streams connected");
                }
                Err(err) => {
                    let err = FeedError::from(err);
                    tracing::warn!(%url, err = %ErrorChain(&err), "candle streams connect failed");
                    retry_at = Some(Instant::now() + backoff.next_delay());
                }
            }
        }
        if !wanted && ws.is_some() {
            if let Some(mut stream) = ws.take() {
                let _ = stream.close(None).await;
            }
            reg.pending.clear();
            tracing::debug!(%url, "candle streams idle, closed");
        }

        tokio::select! {
            cmd = cmds.recv() => match cmd {
                Some(Cmd::Watch { name, reply }) => {
                    let _ = reply.send(reg.watch(name));
                }
                Some(Cmd::Release(name)) => reg.release(&name),
                Some(Cmd::Seed { name, candle, as_of_ms }) => {
                    for (name, candle, closed) in protocol.seed(&name, candle, as_of_ms) {
                        reg.publish(&name, HubEvent::Candle { candle, closed });
                    }
                }
                None => break,
            },
            msg = next_message(&mut ws) => match msg {
                Some(Ok(Message::Text(text))) => {
                    for (name, candle, closed) in protocol.parse(&text) {
                        reg.publish(&name, HubEvent::Candle { candle, closed });
                    }
                }
                Some(Ok(_)) => {}
                Some(Err(err)) => {
                    let err = FeedError::from(err);
                    tracing::warn!(%url, err = %ErrorChain(&err), "candle streams dropped");
                    ws = None;
                    retry_at = Some(Instant::now() + backoff.next_delay());
                }
                None => {
                    ws = None;
                    retry_at = Some(Instant::now() + backoff.next_delay());
                }
            },
            _ = tick.tick() => {
                if let Some(stream) = ws.as_mut()
                    && let Some((subscribe, names)) = reg.next_batch(protocol.batch())
                {
                    for text in protocol.control(subscribe, &names, next_id) {
                        next_id += 1;
                        if stream.send(Message::Text(text.into())).await.is_err() {
                            ws = None;
                            retry_at = Some(Instant::now() + backoff.next_delay());
                            break;
                        }
                    }
                }
            },
            _ = ping.tick(), if ping_text.is_some() && ws.is_some() => {
                if let (Some(stream), Some(text)) = (ws.as_mut(), ping_text.as_ref())
                    && stream.send(Message::Text(text.clone().into())).await.is_err()
                {
                    ws = None;
                    retry_at = Some(Instant::now() + backoff.next_delay());
                }
            },
            () = sleep_until(retry_at), if ws.is_none() && wanted => {}
        }
    }
}

async fn next_message(ws: &mut Option<WsStream>) -> Option<Result<Message, tungstenite::Error>> {
    match ws.as_mut() {
        Some(stream) => stream.next().await,
        None => std::future::pending().await,
    }
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_viewer_subscribes_last_viewer_unsubscribes() {
        let mut reg = Registry::new(10);
        let _a = reg.watch("x".into());
        let _b = reg.watch("x".into());
        assert_eq!(reg.next_batch(50), Some((true, vec!["x".to_string()])));
        reg.release("x");
        assert_eq!(reg.next_batch(50), None, "one viewer left, stay subscribed");
        reg.release("x");
        assert_eq!(reg.next_batch(50), Some((false, vec!["x".to_string()])));
        assert!(reg.streams.is_empty());
    }

    #[test]
    fn quick_open_and_close_sends_nothing() {
        let mut reg = Registry::new(10);
        let _a = reg.watch("x".into());
        reg.release("x");
        assert_eq!(reg.next_batch(50), None);
    }

    #[test]
    fn batches_respect_the_limit_and_reconnect_resubscribes() {
        let mut reg = Registry::new(10);
        let held: Vec<_> = ["a", "b", "c"].iter().map(|n| reg.watch((*n).into())).collect();
        assert!(held.iter().all(Option::is_some));
        let (_, first) = reg.next_batch(2).unwrap_or_default();
        assert_eq!(first.len(), 2);
        let (_, rest) = reg.next_batch(2).unwrap_or_default();
        assert_eq!(rest.len(), 1);
        reg.release("a");
        reg.resubscribe_all();
        let (subscribe, names) = reg.next_batch(10).unwrap_or_default();
        assert!(subscribe);
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn refuses_streams_past_the_cap() {
        let mut reg = Registry::new(3);
        let held: Vec<_> = (0..3).map(|i| reg.watch(format!("s{i}"))).collect();
        assert!(held.iter().all(Option::is_some));
        assert!(reg.watch("one-too-many".into()).is_none());
    }

    #[test]
    fn viewers_receive_published_candles() {
        let mut reg = Registry::new(10);
        let mut rx = reg.watch("x".into()).unwrap_or_else(|| panic!("watch"));
        let candle = Candle {
            open_time: 1,
            open: 1.0,
            high: 2.0,
            low: 0.5,
            close: 1.5,
            volume: 3.0,
            taker_buy_volume: None,
        };
        reg.publish("x", HubEvent::Candle { candle, closed: false });
        assert_eq!(rx.try_recv().ok(), Some(HubEvent::Candle { candle, closed: false }));
    }
}
