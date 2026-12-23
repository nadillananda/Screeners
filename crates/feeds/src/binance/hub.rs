//! Live candle streams for charts.
//!
//! A chart can show any pair at any timeframe, so these streams are opened on
//! demand over one shared WebSocket. Each stream is reference counted: the
//! first viewer subscribes it at Binance and the last one to leave
//! unsubscribes it. Viewers receive updates through a broadcast channel.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use screeners_core::{Candle, Interval};
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio::time::{Instant, MissedTickBehavior};
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::wire::KlineEvent;
use crate::{Backoff, ErrorChain, FeedError};

/// Upper bound on distinct streams, well under Binance's 1,024 per connection.
const MAX_STREAMS: usize = 300;
/// Binance accepts 5 control messages per second; one per tick stays under.
const CONTROL_TICK: Duration = Duration::from_millis(250);
const CONTROL_BATCH: usize = 50;
const CHANNEL_CAPACITY: usize = 64;

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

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
}

/// Handle to the hub task. Cheap to clone.
#[derive(Clone)]
pub struct KlineHub {
    cmds: mpsc::UnboundedSender<Cmd>,
}

impl KlineHub {
    /// Starts the hub task. `ws_url` is the stream host, for example
    /// `wss://data-stream.binance.vision`.
    pub fn spawn(ws_url: String) -> Self {
        let (cmds, rx) = mpsc::unbounded_channel();
        tokio::spawn(run(format!("{ws_url}/ws"), rx));
        Self { cmds }
    }

    /// Returns `None` when the hub is full or has stopped.
    pub async fn watch(&self, native: &str, interval: Interval) -> Option<KlineWatch> {
        let name = stream_name(native, interval);
        let (reply, rx) = oneshot::channel();
        self.cmds.send(Cmd::Watch { name: name.clone(), reply }).ok()?;
        let events = rx.await.ok()??;
        Some(KlineWatch { events, _release: Release { name, cmds: self.cmds.clone() } })
    }
}

fn stream_name(native: &str, interval: Interval) -> String {
    format!("{}@kline_{}", native.to_ascii_lowercase(), interval.as_str())
}

#[derive(Debug, Clone, PartialEq)]
enum Control {
    Subscribe(String),
    Unsubscribe(String),
}

/// Who watches what, and which control messages still have to go upstream.
/// No I/O here, so it can be tested directly.
#[derive(Default)]
struct Registry {
    streams: HashMap<String, (broadcast::Sender<HubEvent>, usize)>,
    pending: VecDeque<Control>,
}

impl Registry {
    fn watch(&mut self, name: String) -> Option<broadcast::Receiver<HubEvent>> {
        if let Some((tx, refs)) = self.streams.get_mut(&name) {
            *refs += 1;
            return Some(tx.subscribe());
        }
        if self.streams.len() >= MAX_STREAMS {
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

    /// Up to `CONTROL_BATCH` pending messages of the same kind.
    fn next_batch(&mut self) -> Option<(&'static str, Vec<String>)> {
        let subscribe = matches!(self.pending.front()?, Control::Subscribe(_));
        let mut names = Vec::new();
        while names.len() < CONTROL_BATCH {
            match self.pending.front() {
                Some(Control::Subscribe(n)) if subscribe => names.push(n.clone()),
                Some(Control::Unsubscribe(n)) if !subscribe => names.push(n.clone()),
                _ => break,
            }
            self.pending.pop_front();
        }
        Some((if subscribe { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, names))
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

async fn run(url: String, mut cmds: mpsc::UnboundedReceiver<Cmd>) {
    let mut reg = Registry::default();
    let mut ws: Option<WsStream> = None;
    let mut backoff = Backoff::default();
    let mut retry_at: Option<Instant> = None;
    let mut connected_before = false;
    let mut next_id: u64 = 1;
    let mut tick = tokio::time::interval(CONTROL_TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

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
                    tracing::info!(streams = reg.streams.len(), "binance: chart streams connected");
                }
                Err(err) => {
                    let err = FeedError::from(err);
                    tracing::warn!(err = %ErrorChain(&err), "binance: chart streams connect failed");
                    retry_at = Some(Instant::now() + backoff.next_delay());
                }
            }
        }
        if !wanted && ws.is_some() {
            if let Some(mut stream) = ws.take() {
                let _ = stream.close(None).await;
            }
            reg.pending.clear();
            tracing::debug!("binance: chart streams idle, closed");
        }

        tokio::select! {
            cmd = cmds.recv() => match cmd {
                Some(Cmd::Watch { name, reply }) => {
                    let _ = reply.send(reg.watch(name));
                }
                Some(Cmd::Release(name)) => reg.release(&name),
                None => break,
            },
            msg = next_message(&mut ws) => match msg {
                Some(Ok(Message::Text(text))) => {
                    // Subscription acks ({"result":null,"id":1}) do not parse; skip them.
                    if let Ok(ev) = serde_json::from_str::<KlineEvent>(&text)
                        && let Ok(candle) = ev.k.to_candle()
                    {
                        let name = format!("{}@kline_{}", ev.s.to_ascii_lowercase(), ev.k.i);
                        reg.publish(&name, HubEvent::Candle { candle, closed: ev.k.x });
                    }
                }
                Some(Ok(_)) => {}
                Some(Err(err)) => {
                    let err = FeedError::from(err);
                    tracing::warn!(err = %ErrorChain(&err), "binance: chart streams dropped");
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
                    && let Some((method, params)) = reg.next_batch()
                {
                    let msg = serde_json::json!({ "method": method, "params": params, "id": next_id });
                    next_id += 1;
                    if stream.send(Message::Text(msg.to_string().into())).await.is_err() {
                        ws = None;
                        retry_at = Some(Instant::now() + backoff.next_delay());
                    }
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
    fn stream_names_match_binance() {
        assert_eq!(stream_name("BTCUSDT", Interval::M15), "btcusdt@kline_15m");
    }

    #[test]
    fn first_viewer_subscribes_last_viewer_unsubscribes() {
        let mut reg = Registry::default();
        let _a = reg.watch("x".into());
        let _b = reg.watch("x".into());
        assert_eq!(reg.next_batch(), Some(("SUBSCRIBE", vec!["x".to_string()])));
        reg.release("x");
        assert_eq!(reg.next_batch(), None, "one viewer left, stay subscribed");
        reg.release("x");
        assert_eq!(reg.next_batch(), Some(("UNSUBSCRIBE", vec!["x".to_string()])));
        assert!(reg.streams.is_empty());
    }

    #[test]
    fn quick_open_and_close_sends_nothing() {
        let mut reg = Registry::default();
        let _a = reg.watch("x".into());
        reg.release("x");
        assert_eq!(reg.next_batch(), None);
    }

    #[test]
    fn batches_group_by_kind_and_reconnect_resubscribes() {
        let mut reg = Registry::default();
        let _a = reg.watch("a".into());
        let _b = reg.watch("b".into());
        let (_, names) = reg.next_batch().unwrap_or_default();
        assert_eq!(names.len(), 2);
        reg.release("a");
        reg.resubscribe_all();
        assert_eq!(reg.next_batch(), Some(("SUBSCRIBE", vec!["b".to_string()])));
    }

    #[test]
    fn refuses_streams_past_the_cap() {
        let mut reg = Registry::default();
        let held: Vec<_> = (0..MAX_STREAMS).map(|i| reg.watch(format!("s{i}"))).collect();
        assert!(held.iter().all(Option::is_some));
        assert!(reg.watch("one-too-many".into()).is_none());
    }

    #[test]
    fn viewers_receive_published_candles() {
        let mut reg = Registry::default();
        let mut rx = reg.watch("x".into()).unwrap_or_else(|| panic!("watch"));
        let candle =
            Candle { open_time: 1, open: 1.0, high: 2.0, low: 0.5, close: 1.5, volume: 3.0 };
        reg.publish("x", HubEvent::Candle { candle, closed: false });
        assert_eq!(rx.try_recv().ok(), Some(HubEvent::Candle { candle, closed: false }));
    }
}
