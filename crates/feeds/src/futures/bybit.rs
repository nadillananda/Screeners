//! Bybit linear perpetuals: funding, open interest and mark price for every
//! symbol in one call, the long/short account ratio per symbol, and the
//! liquidation stream per symbol. Bybit allows about 600 calls per 5
//! seconds per IP; a refresh uses one, long/short one per coin.

use screeners_core::{Funding, LiqSide, Liquidation, LongShort, PerpStat, PerpVenue};
use serde::Deserialize;

use super::{get_json, usdt_base};
use crate::{FeedError, now_ms, parse_num};

pub const DEFAULT_REST: &str = "https://api.bybit.com";
pub const DEFAULT_WS: &str = "wss://stream.bybit.com";

#[derive(Deserialize)]
struct Envelope<T> {
    result: List<T>,
}

#[derive(Deserialize)]
struct List<T> {
    list: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ticker {
    symbol: String,
    #[serde(default)]
    mark_price: String,
    #[serde(default)]
    funding_rate: String,
    #[serde(default)]
    next_funding_time: String,
    #[serde(default)]
    open_interest_value: String,
    #[serde(default)]
    funding_interval_hour: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ratio {
    buy_ratio: String,
}

pub async fn stats(http: &reqwest::Client, rest: &str) -> Result<Vec<PerpStat>, FeedError> {
    let env: Envelope<Ticker> =
        get_json(http.get(format!("{rest}/v5/market/tickers")).query(&[("category", "linear")]))
            .await?;
    Ok(ticker_stats(env.result.list))
}

fn ticker_stats(list: Vec<Ticker>) -> Vec<PerpStat> {
    list.into_iter()
        .filter_map(|t| {
            Some(PerpStat {
                venue: PerpVenue::Bybit,
                base: usdt_base(&t.symbol)?,
                funding: parse_num(&t.funding_rate).ok().map(|rate| Funding {
                    rate,
                    interval_hours: t
                        .funding_interval_hour
                        .as_deref()
                        .and_then(|h| h.parse().ok())
                        .unwrap_or(8.0),
                    next_at: t.next_funding_time.parse().ok(),
                }),
                open_interest_usd: parse_num(&t.open_interest_value).ok(),
                mark: parse_num(&t.mark_price).ok(),
                relayed: false,
            })
        })
        .collect()
}

pub async fn long_short(
    http: &reqwest::Client,
    rest: &str,
    top: &[String],
) -> Result<Vec<LongShort>, FeedError> {
    let mut out = Vec::new();
    for base in top {
        let symbol = format!("{base}USDT");
        let env: Envelope<Ratio> =
            match get_json(http.get(format!("{rest}/v5/market/account-ratio")).query(&[
                ("category", "linear"),
                ("symbol", symbol.as_str()),
                ("period", "5min"),
                ("limit", "1"),
            ]))
            .await
            {
                Ok(env) => env,
                Err(FeedError::Http(e)) if e.status().is_some_and(|s| s.is_client_error()) => {
                    continue;
                }
                Err(err) => return Err(err),
            };
        if let Some(r) = env.result.list.first() {
            out.push(LongShort {
                venue: PerpVenue::Bybit,
                base: base.clone(),
                long_pct: parse_num(&r.buy_ratio)? * 100.0,
                at: now_ms(),
            });
        }
    }
    Ok(out)
}

pub fn liquidation_url(ws: &str) -> String {
    format!("{ws}/v5/public/linear")
}

/// Subscribe messages for the coins in `top`, ten topics per message.
pub fn liquidation_subscriptions(top: &[String]) -> Vec<String> {
    let topics: Vec<String> = top.iter().map(|b| format!("allLiquidation.{b}USDT")).collect();
    topics
        .chunks(10)
        .map(|c| serde_json::json!({ "op": "subscribe", "args": c }).to_string())
        .collect()
}

#[derive(Deserialize)]
struct LiqFrame {
    data: Vec<LiqItem>,
}

#[derive(Deserialize)]
struct LiqItem {
    #[serde(rename = "T")]
    time: i64,
    s: String,
    /// "Buy" means a long was liquidated (Bybit's own convention).
    #[serde(rename = "S")]
    side: String,
    v: String,
    p: String,
}

pub fn parse_liquidations(text: &str) -> Vec<Liquidation> {
    let Ok(frame) = serde_json::from_str::<LiqFrame>(text) else { return Vec::new() };
    frame
        .data
        .into_iter()
        .filter_map(|i| {
            let price = parse_num(&i.p).ok()?;
            Some(Liquidation {
                venue: PerpVenue::Bybit,
                base: usdt_base(&i.s)?,
                side: if i.side == "Buy" { LiqSide::Long } else { LiqSide::Short },
                price,
                usd: price * parse_num(&i.v).ok()?,
                at: i.time,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tickers_and_liquidations() {
        let env: Envelope<Ticker> =
            serde_json::from_str(include_str!("../../tests/fixtures/bybit_linear_tickers.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let stats = ticker_stats(env.result.list);
        assert_eq!(stats.len(), 1);
        assert_eq!(stats[0].open_interest_usd, Some(4_765_437_000.73));
        assert_eq!(
            stats[0].funding.map(|f| (f.rate, f.next_at)),
            Some((-0.000014, Some(1_739_520_000_000)))
        );

        let liqs = parse_liquidations(
            r#"{"topic":"allLiquidation.BTCUSDT","type":"snapshot","ts":1739502303204,"data":[{"T":1739502302929,"s":"BTCUSDT","S":"Sell","v":"0.5","p":"96000"}]}"#,
        );
        assert_eq!((liqs[0].side, liqs[0].usd), (LiqSide::Short, 48_000.0));
        assert_eq!(liquidation_subscriptions(&["BTC".into(), "ETH".into()]).len(), 1);
    }
}
