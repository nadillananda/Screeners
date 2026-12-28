//! Binance USDⓈ-M futures: funding and mark price for every symbol in one
//! call, open interest and the long/short account ratio per symbol, and the
//! all-market liquidation stream. Weight limit 2,400 a minute; one refresh
//! of 30 coins costs about 70, and long/short is read every 5 minutes.

use std::collections::HashMap;

use screeners_core::{Funding, LiqSide, Liquidation, LongShort, PerpStat, PerpVenue};
use serde::Deserialize;

use super::{get_json, usdt_base};
use crate::{FeedError, now_ms, parse_num};

pub const DEFAULT_REST: &str = "https://fapi.binance.com";
pub const DEFAULT_WS: &str = "wss://fstream.binance.com";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Premium {
    symbol: String,
    mark_price: String,
    last_funding_rate: String,
    next_funding_time: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FundingInfo {
    symbol: String,
    funding_interval_hours: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenInterest {
    open_interest: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ratio {
    long_account: String,
}

/// Funding for every USDT perpetual, and open interest for the coins in `top`.
pub async fn stats(
    http: &reqwest::Client,
    rest: &str,
    top: &[String],
) -> Result<Vec<PerpStat>, FeedError> {
    let premiums: Vec<Premium> = get_json(http.get(format!("{rest}/fapi/v1/premiumIndex"))).await?;
    let intervals: Vec<FundingInfo> =
        get_json(http.get(format!("{rest}/fapi/v1/fundingInfo"))).await?;
    let mut stats = funding_stats(&premiums, &intervals);
    for stat in stats.iter_mut().filter(|s| top.contains(&s.base)) {
        let Some(p) = premiums.iter().find(|p| usdt_base(&p.symbol).as_deref() == Some(&stat.base))
        else {
            continue;
        };
        let oi: OpenInterest = match get_json(
            http.get(format!("{rest}/fapi/v1/openInterest"))
                .query(&[("symbol", p.symbol.as_str())]),
        )
        .await
        {
            Ok(oi) => oi,
            // Settling or delisted symbols still show in the premium index.
            Err(FeedError::Http(e)) if e.status().is_some_and(|s| s.is_client_error()) => continue,
            Err(err) => return Err(err),
        };
        stat.open_interest_usd =
            Some(parse_num(&oi.open_interest)? * stat.mark.unwrap_or_default());
    }
    Ok(stats)
}

fn funding_stats(premiums: &[Premium], intervals: &[FundingInfo]) -> Vec<PerpStat> {
    let hours: HashMap<&str, f64> =
        intervals.iter().map(|i| (i.symbol.as_str(), i.funding_interval_hours)).collect();
    premiums
        .iter()
        .filter_map(|p| {
            Some(PerpStat {
                venue: PerpVenue::Binance,
                base: usdt_base(&p.symbol)?,
                funding: Some(Funding {
                    rate: parse_num(&p.last_funding_rate).ok()?,
                    interval_hours: hours.get(p.symbol.as_str()).copied().unwrap_or(8.0),
                    next_at: Some(p.next_funding_time),
                }),
                open_interest_usd: None,
                mark: parse_num(&p.mark_price).ok(),
                relayed: false,
            })
        })
        .collect()
}

/// Share of accounts long, over the last 5 minutes, for each coin in `top`.
pub async fn long_short(
    http: &reqwest::Client,
    rest: &str,
    top: &[String],
) -> Result<Vec<LongShort>, FeedError> {
    let mut out = Vec::new();
    for base in top {
        let symbol = format!("{base}USDT");
        let rows: Vec<Ratio> = match get_json(
            http.get(format!("{rest}/futures/data/globalLongShortAccountRatio")).query(&[
                ("symbol", symbol.as_str()),
                ("period", "5m"),
                ("limit", "1"),
            ]),
        )
        .await
        {
            Ok(rows) => rows,
            // Not every coin has a perpetual.
            Err(FeedError::Http(e)) if e.status().is_some_and(|s| s.as_u16() == 400) => continue,
            Err(err) => return Err(err),
        };
        if let Some(r) = rows.first() {
            out.push(LongShort {
                venue: PerpVenue::Binance,
                base: base.clone(),
                long_pct: parse_num(&r.long_account)? * 100.0,
                at: now_ms(),
            });
        }
    }
    Ok(out)
}

/// The all-market liquidation stream.
pub fn liquidation_url(ws: &str) -> String {
    format!("{ws}/ws/!forceOrder@arr")
}

#[derive(Deserialize)]
struct ForceOrder {
    o: Order,
}

#[derive(Deserialize)]
struct Order {
    s: String,
    /// SELL closes a long.
    #[serde(rename = "S")]
    side: String,
    p: String,
    ap: String,
    z: String,
    #[serde(rename = "T")]
    time: i64,
}

pub fn parse_liquidation(text: &str) -> Option<Liquidation> {
    let f: ForceOrder = serde_json::from_str(text).ok()?;
    let avg = parse_num(&f.o.ap).ok().filter(|p| *p > 0.0);
    let price = avg.or_else(|| parse_num(&f.o.p).ok())?;
    Some(Liquidation {
        venue: PerpVenue::Binance,
        base: usdt_base(&f.o.s)?,
        side: if f.o.side == "SELL" { LiqSide::Long } else { LiqSide::Short },
        price,
        usd: price * parse_num(&f.o.z).ok()?,
        at: f.o.time,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_funding_and_liquidations() {
        let premiums: Vec<Premium> =
            serde_json::from_str(include_str!("../../tests/fixtures/binance_premium_index.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let intervals: Vec<FundingInfo> =
            serde_json::from_str(r#"[{"symbol":"1000PEPEUSDT","adjustedFundingRateCap":"0.02","adjustedFundingRateFloor":"-0.02","fundingIntervalHours":4,"disclaimer":false}]"#)
                .unwrap_or_else(|e| panic!("{e}"));
        let stats = funding_stats(&premiums, &intervals);
        assert_eq!(stats.len(), 2, "the coin-margined symbol is left out");
        assert_eq!(stats[0].funding.map(|f| (f.rate, f.interval_hours)), Some((0.00038246, 8.0)));
        assert_eq!(stats[1].base, "PEPE");
        assert_eq!(stats[1].funding.map(|f| f.interval_hours), Some(4.0));

        let liq = parse_liquidation(r#"{"e":"forceOrder","E":1568014460893,"o":{"s":"BTCUSDT","S":"SELL","o":"LIMIT","f":"IOC","q":"0.014","p":"9910","ap":"9910","X":"FILLED","l":"0.014","z":"0.014","T":1568014460893}}"#)
            .unwrap_or_else(|| panic!("liquidation"));
        assert_eq!((liq.base.as_str(), liq.side), ("BTC", LiqSide::Long));
        assert!((liq.usd - 138.74).abs() < 1e-9);
    }
}
