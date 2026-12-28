//! OKX USDT perpetual swaps: open interest and mark price for every swap in
//! one call each, funding per swap, the long/short account ratio per coin,
//! and the swap liquidation channel. Public limits are about 10 to 20
//! calls per 2 seconds per IP, so per-swap calls are spaced out.

use std::collections::HashMap;
use std::time::Duration;

use screeners_core::{Funding, LiqSide, Liquidation, LongShort, PerpStat, PerpVenue, perp_base};
use serde::Deserialize;

use super::get_json;
use crate::{FeedError, now_ms, parse_num};

pub const DEFAULT_REST: &str = "https://www.okx.com";
pub const DEFAULT_WS: &str = "wss://ws.okx.com:8443";
const GAP: Duration = Duration::from_millis(250);

#[derive(Deserialize)]
struct Envelope<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Instrument {
    inst_id: String,
    #[serde(default)]
    ct_val: String,
    #[serde(default)]
    settle_ccy: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenInterest {
    inst_id: String,
    #[serde(default)]
    oi_usd: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mark {
    inst_id: String,
    mark_px: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FundingRate {
    funding_rate: String,
    funding_time: String,
    #[serde(default)]
    next_funding_time: String,
}

/// The coin of a USDT swap like `BTC-USDT-SWAP`.
fn swap_base(inst_id: &str) -> Option<String> {
    inst_id.strip_suffix("-USDT-SWAP").filter(|b| !b.is_empty()).map(perp_base)
}

/// Contract size of each USDT swap, to turn contracts into coins.
pub async fn contract_sizes(
    http: &reqwest::Client,
    rest: &str,
) -> Result<HashMap<String, f64>, FeedError> {
    let env: Envelope<Instrument> = get_json(
        http.get(format!("{rest}/api/v5/public/instruments")).query(&[("instType", "SWAP")]),
    )
    .await?;
    Ok(sizes(env.data))
}

fn sizes(list: Vec<Instrument>) -> HashMap<String, f64> {
    list.into_iter()
        .filter(|i| i.settle_ccy == "USDT")
        .filter_map(|i| Some((i.inst_id, parse_num(&i.ct_val).ok()?)))
        .collect()
}

/// Open interest and mark price for every USDT swap, and funding for the
/// coins in `top`.
pub async fn stats(
    http: &reqwest::Client,
    rest: &str,
    top: &[String],
) -> Result<Vec<PerpStat>, FeedError> {
    let oi: Envelope<OpenInterest> = get_json(
        http.get(format!("{rest}/api/v5/public/open-interest")).query(&[("instType", "SWAP")]),
    )
    .await?;
    let marks: Envelope<Mark> = get_json(
        http.get(format!("{rest}/api/v5/public/mark-price")).query(&[("instType", "SWAP")]),
    )
    .await?;
    let mut stats = swap_stats(oi.data, &marks.data);
    for stat in stats.iter_mut().filter(|s| top.contains(&s.base)) {
        tokio::time::sleep(GAP).await;
        let inst = format!("{}-USDT-SWAP", stat.base);
        let env: Envelope<FundingRate> = match get_json(
            http.get(format!("{rest}/api/v5/public/funding-rate"))
                .query(&[("instId", inst.as_str())]),
        )
        .await
        {
            Ok(env) => env,
            Err(FeedError::Http(e)) if e.status().is_some_and(|s| s.is_client_error()) => continue,
            Err(err) => return Err(err),
        };
        stat.funding = env.data.first().and_then(funding);
    }
    Ok(stats)
}

fn swap_stats(oi: Vec<OpenInterest>, marks: &[Mark]) -> Vec<PerpStat> {
    let marks: HashMap<&str, f64> = marks
        .iter()
        .filter_map(|m| Some((m.inst_id.as_str(), parse_num(&m.mark_px).ok()?)))
        .collect();
    oi.into_iter()
        .filter_map(|o| {
            Some(PerpStat {
                venue: PerpVenue::Okx,
                base: swap_base(&o.inst_id)?,
                funding: None,
                open_interest_usd: parse_num(&o.oi_usd).ok(),
                mark: marks.get(o.inst_id.as_str()).copied(),
                relayed: false,
            })
        })
        .collect()
}

fn funding(f: &FundingRate) -> Option<Funding> {
    let at: i64 = f.funding_time.parse().ok()?;
    let next: Option<i64> = f.next_funding_time.parse().ok();
    // The gap between payments gives the interval; most swaps pay every 8 hours.
    let hours = next.map_or(8.0, |n| ((n - at) as f64 / 3_600_000.0).clamp(1.0, 8.0));
    Some(Funding {
        rate: parse_num(&f.funding_rate).ok()?,
        interval_hours: hours,
        next_at: Some(at),
    })
}

/// Share of accounts long for each coin in `top`, from the long to short ratio.
pub async fn long_short(
    http: &reqwest::Client,
    rest: &str,
    top: &[String],
) -> Result<Vec<LongShort>, FeedError> {
    let mut out = Vec::new();
    for base in top {
        tokio::time::sleep(GAP).await;
        let env: Envelope<[String; 2]> = match get_json(
            http.get(format!("{rest}/api/v5/rubik/stat/contracts/long-short-account-ratio"))
                .query(&[("ccy", base.as_str()), ("period", "5m")]),
        )
        .await
        {
            Ok(env) => env,
            Err(FeedError::Http(e)) if e.status().is_some_and(|s| s.is_client_error()) => continue,
            Err(err) => return Err(err),
        };
        if let Some(pct) = env.data.first().and_then(|[_, ratio]| ratio_to_pct(ratio)) {
            out.push(LongShort {
                venue: PerpVenue::Okx,
                base: base.clone(),
                long_pct: pct,
                at: now_ms(),
            });
        }
    }
    Ok(out)
}

fn ratio_to_pct(ratio: &str) -> Option<f64> {
    let r = parse_num(ratio).ok().filter(|r| *r >= 0.0)?;
    Some(r / (1.0 + r) * 100.0)
}

pub fn liquidation_url(ws: &str) -> String {
    format!("{ws}/ws/v5/public")
}

pub const LIQUIDATION_SUBSCRIBE: &str =
    r#"{"op":"subscribe","args":[{"channel":"liquidation-orders","instType":"SWAP"}]}"#;

#[derive(Deserialize)]
struct LiqFrame {
    data: Vec<LiqOrder>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiqOrder {
    inst_id: String,
    details: Vec<LiqDetail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LiqDetail {
    /// `long` or `short` in hedge mode, `net` otherwise.
    #[serde(default)]
    pos_side: String,
    /// The liquidation order's side: `sell` closes a long.
    side: String,
    bk_px: String,
    /// In contracts.
    sz: String,
    ts: String,
}

/// Liquidations in one channel frame. `sizes` turns contracts into coins.
pub fn parse_liquidations(text: &str, sizes: &HashMap<String, f64>) -> Vec<Liquidation> {
    let Ok(frame) = serde_json::from_str::<LiqFrame>(text) else { return Vec::new() };
    let mut out = Vec::new();
    for order in frame.data {
        let (Some(base), Some(ct)) = (swap_base(&order.inst_id), sizes.get(&order.inst_id)) else {
            continue;
        };
        for d in order.details {
            let (Ok(price), Ok(sz), Ok(at)) = (parse_num(&d.bk_px), parse_num(&d.sz), d.ts.parse())
            else {
                continue;
            };
            let long = match d.pos_side.as_str() {
                "long" => true,
                "short" => false,
                _ => d.side == "sell",
            };
            out.push(Liquidation {
                venue: PerpVenue::Okx,
                base: base.clone(),
                side: if long { LiqSide::Long } else { LiqSide::Short },
                price,
                usd: price * sz * ct,
                at,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_swaps_funding_ratios_and_liquidations() {
        let inst: Envelope<Instrument> = serde_json::from_str(
            r#"{"code":"0","data":[{"instId":"BTC-USDT-SWAP","ctVal":"0.01","settleCcy":"USDT","instType":"SWAP"},{"instId":"BTC-USD-SWAP","ctVal":"100","settleCcy":"BTC"}]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let sizes = sizes(inst.data);
        assert_eq!(sizes.len(), 1);

        let oi: Envelope<OpenInterest> = serde_json::from_str(
            r#"{"code":"0","data":[{"instId":"BTC-USDT-SWAP","instType":"SWAP","oi":"2125418","oiCcy":"21254.18","oiUsd":"2040000000.5","ts":"1739502303204"},{"instId":"BTC-USD-SWAP","instType":"SWAP","oi":"1","oiCcy":"1","oiUsd":"100","ts":"1"}]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let marks = vec![Mark { inst_id: "BTC-USDT-SWAP".into(), mark_px: "96000".into() }];
        let stats = swap_stats(oi.data, &marks);
        assert_eq!(stats.len(), 1);
        assert_eq!(
            (stats[0].open_interest_usd, stats[0].mark),
            (Some(2_040_000_000.5), Some(96000.0))
        );

        let f = FundingRate {
            funding_rate: "0.0001".into(),
            funding_time: "1739520000000".into(),
            next_funding_time: "1739548800000".into(),
        };
        assert_eq!(funding(&f).map(|f| f.interval_hours), Some(8.0));
        assert_eq!(ratio_to_pct("3"), Some(75.0));

        let liqs = parse_liquidations(
            r#"{"arg":{"channel":"liquidation-orders","instType":"SWAP"},"data":[{"details":[{"bkLoss":"0","bkPx":"96000","ccy":"","posSide":"net","side":"buy","sz":"50","ts":"1739502303204"}],"instFamily":"BTC-USDT","instId":"BTC-USDT-SWAP","instType":"SWAP","uly":"BTC-USDT"}]}"#,
            &sizes,
        );
        assert_eq!(liqs.len(), 1);
        assert_eq!((liqs[0].side, liqs[0].usd), (LiqSide::Short, 48_000.0));
    }
}
