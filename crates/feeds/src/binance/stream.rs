use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use screeners_core::{Exchange, MarketEvent};
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use super::Binance;
use super::rest;
use super::wire::{KlineEvent, StreamMiniTicker};
use crate::{Backoff, ErrorChain, FeedError};

/// Binance accepts 5 inbound messages per second per connection, so
/// subscriptions go out in batches with a pause between them.
const SUBSCRIBE_BATCH: usize = 100;
const SUBSCRIBE_PAUSE: Duration = Duration::from_millis(300);

/// A connection that stays up this long resets the backoff.
const HEALTHY_AFTER: Duration = Duration::from_secs(60);

pub(super) async fn tickers(
    feed: Arc<Binance>,
    ids: Arc<HashMap<String, String>>,
    events: mpsc::Sender<MarketEvent>,
) {
    let url = format!("{}/ws/!miniTicker@arr", feed.cfg.ws_url);
    let mut backoff = Backoff::default();
    loop {
        let started = tokio::time::Instant::now();
        let result = run_tickers(&url, &ids, &events).await;
        if events.send(status(false)).await.is_err() || matches!(result, Err(FeedError::Closed)) {
            return;
        }
        if let Err(err) = result {
            tracing::warn!(err = %ErrorChain(&err), "binance: ticker stream dropped");
        }
        if started.elapsed() > HEALTHY_AFTER {
            backoff.reset();
        }
        backoff.wait().await;
    }
}

async fn run_tickers(
    url: &str,
    ids: &HashMap<String, String>,
    events: &mpsc::Sender<MarketEvent>,
) -> Result<(), FeedError> {
    let (mut ws, _) = connect_async(url).await?;
    events.send(status(true)).await?;
    tracing::info!("binance: ticker stream connected");

    while let Some(msg) = ws.next().await {
        let Message::Text(text) = msg? else { continue };
        let rows: Vec<StreamMiniTicker> =
            serde_json::from_str(&text).map_err(|e| FeedError::Parse(e.to_string()))?;
        for row in rows {
            let Some(pair_id) = ids.get(&row.s) else { continue };
            match row.to_ticker() {
                Ok(ticker) => {
                    events.send(MarketEvent::Ticker { pair_id: pair_id.clone(), ticker }).await?
                }
                Err(err) => tracing::debug!(symbol = %row.s, %err, "binance: bad ticker"),
            }
        }
    }
    Ok(())
}

pub(super) async fn klines(
    feed: Arc<Binance>,
    ids: Arc<HashMap<String, String>>,
    top: Vec<String>,
    events: mpsc::Sender<MarketEvent>,
) {
    let tracked: Vec<(String, String)> = top
        .into_iter()
        .filter_map(|native| ids.get(&native).map(|id| (native, id.clone())))
        .collect();
    let mut backoff = Backoff::default();
    loop {
        let started = tokio::time::Instant::now();
        match run_klines(&feed, &tracked, &events).await {
            Err(FeedError::Closed) => return,
            Err(err) => tracing::warn!(err = %ErrorChain(&err), "binance: kline stream dropped"),
            Ok(()) => tracing::info!("binance: kline stream closed by server"),
        }
        if started.elapsed() > HEALTHY_AFTER {
            backoff.reset();
        }
        backoff.wait().await;
    }
}

async fn run_klines(
    feed: &Binance,
    tracked: &[(String, String)],
    events: &mpsc::Sender<MarketEvent>,
) -> Result<(), FeedError> {
    let cfg = &feed.cfg;
    let (mut ws, _) = connect_async(format!("{}/ws", cfg.ws_url)).await?;

    let streams: Vec<String> = tracked
        .iter()
        .map(|(native, _)| format!("{}@kline_{}", native.to_lowercase(), cfg.interval.as_str()))
        .collect();
    for (i, batch) in streams.chunks(SUBSCRIBE_BATCH).enumerate() {
        let msg = serde_json::json!({ "method": "SUBSCRIBE", "params": batch, "id": i + 1 });
        ws.send(Message::Text(msg.to_string().into())).await?;
        tokio::time::sleep(SUBSCRIBE_PAUSE).await;
    }

    // Unread frames wait in the socket while history loads.
    rest::backfill(
        &feed.http,
        &cfg.rest_url,
        tracked,
        cfg.interval,
        cfg.backfill,
        now_ms(),
        events,
    )
    .await?;
    tracing::info!(pairs = tracked.len(), interval = cfg.interval.as_str(), "binance: klines live");

    let ids: HashMap<&str, &str> =
        tracked.iter().map(|(n, id)| (n.as_str(), id.as_str())).collect();
    while let Some(msg) = ws.next().await {
        let Message::Text(text) = msg? else { continue };
        // Subscription acks look like {"result":null,"id":1}; skip them.
        let Ok(ev) = serde_json::from_str::<KlineEvent>(&text) else { continue };
        let Some(pair_id) = ids.get(ev.s.as_str()) else { continue };
        let candle = ev.k.to_candle()?;
        events
            .send(MarketEvent::Candle { pair_id: (*pair_id).to_string(), candle, closed: ev.k.x })
            .await?;
    }
    Ok(())
}

fn status(connected: bool) -> MarketEvent {
    MarketEvent::Status { exchange: Exchange::Binance, connected }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}
