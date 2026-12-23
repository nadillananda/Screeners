use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use screeners_core::{Exchange, MarketEvent};
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use super::wire::StreamMiniTicker;
use crate::{Backoff, ErrorChain, FeedError};

/// A connection that stays up this long resets the backoff.
const HEALTHY_AFTER: Duration = Duration::from_secs(60);

/// Follows `!miniTicker@arr` until the engine goes away.
pub(super) async fn tickers(
    url: String,
    ids: Arc<HashMap<String, String>>,
    events: mpsc::Sender<MarketEvent>,
) {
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

fn status(connected: bool) -> MarketEvent {
    MarketEvent::Status { exchange: Exchange::Binance, connected }
}
