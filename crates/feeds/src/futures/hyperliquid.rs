//! Hyperliquid's public info API: funding, open interest and mark price for
//! every perpetual in one call, and predicted funding for Binance and Bybit
//! in another. Both cost 20 of the 1,200 weight a minute allowed per IP.

use screeners_core::{Funding, PerpStat, PerpVenue, perp_base};
use serde::Deserialize;
use serde_json::json;

use super::get_json;
use crate::{FeedError, now_ms, parse_num};

pub const DEFAULT_URL: &str = "https://api.hyperliquid.xyz";

#[derive(Deserialize)]
struct Meta {
    universe: Vec<Asset>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asset {
    name: String,
    #[serde(default)]
    is_delisted: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ctx {
    funding: String,
    open_interest: String,
    mark_px: String,
}

/// `[coin, [[exchange, rate or null], ...]]` for each coin.
type PredictedList = Vec<(String, Vec<(String, Option<Predicted>)>)>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Predicted {
    funding_rate: String,
    next_funding_time: Option<i64>,
    funding_interval_hours: Option<f64>,
}

/// Hyperliquid's own perpetuals, and Binance and Bybit funding as
/// Hyperliquid relays it (funding only).
pub async fn stats(
    http: &reqwest::Client,
    url: &str,
) -> Result<(Vec<PerpStat>, Vec<PerpStat>), FeedError> {
    let info = format!("{url}/info");
    let (meta, ctxs): (Meta, Vec<Ctx>) =
        get_json(http.post(&info).json(&json!({ "type": "metaAndAssetCtxs" }))).await?;
    let own = own_stats(&meta, &ctxs, now_ms());
    let predicted: PredictedList =
        get_json(http.post(&info).json(&json!({ "type": "predictedFundings" }))).await?;
    Ok((own, relayed(predicted)))
}

fn own_stats(meta: &Meta, ctxs: &[Ctx], now: i64) -> Vec<PerpStat> {
    // Funding is paid every hour, on the hour.
    let next = (now / 3_600_000 + 1) * 3_600_000;
    meta.universe
        .iter()
        .zip(ctxs)
        .filter(|(a, _)| !a.is_delisted)
        .filter_map(|(a, c)| {
            let mark = parse_num(&c.mark_px).ok()?;
            Some(PerpStat {
                venue: PerpVenue::Hyperliquid,
                base: perp_base(&a.name),
                funding: Some(Funding {
                    rate: parse_num(&c.funding).ok()?,
                    interval_hours: 1.0,
                    next_at: Some(next),
                }),
                open_interest_usd: Some(parse_num(&c.open_interest).ok()? * mark),
                mark: Some(mark),
                relayed: false,
            })
        })
        .collect()
}

/// Exchanges with no rate for a coin come as `null`.
fn relayed(predicted: PredictedList) -> Vec<PerpStat> {
    let mut out = Vec::new();
    for (coin, venues) in predicted {
        for (venue, p) in venues {
            let Some(p) = p else { continue };
            let venue = match venue.as_str() {
                "BinPerp" => PerpVenue::Binance,
                "BybitPerp" => PerpVenue::Bybit,
                _ => continue,
            };
            let Ok(rate) = parse_num(&p.funding_rate) else { continue };
            out.push(PerpStat {
                venue,
                base: perp_base(&coin),
                funding: Some(Funding {
                    rate,
                    interval_hours: p.funding_interval_hours.unwrap_or(8.0),
                    next_at: p.next_funding_time,
                }),
                open_interest_usd: None,
                mark: None,
                relayed: true,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_perpetuals_and_relayed_funding() {
        let (meta, ctxs): (Meta, Vec<Ctx>) =
            serde_json::from_str(include_str!("../../tests/fixtures/hyperliquid_meta_ctxs.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let own = own_stats(&meta, &ctxs, 1_798_430_000_000);
        assert_eq!(own.len(), 2, "the delisted one is left out");
        let btc = &own[0];
        assert_eq!((btc.base.as_str(), btc.mark), ("BTC", Some(48272.0)));
        assert!((btc.open_interest_usd.unwrap_or_default() - 50232.64026 * 48272.0).abs() < 1.0);
        assert_eq!(
            btc.funding.map(|f| (f.interval_hours, f.next_at)),
            Some((1.0, Some(1_798_430_400_000)))
        );
        assert_eq!(own[1].base, "PEPE", "kPEPE is PEPE in thousands");

        let predicted: PredictedList =
            serde_json::from_str(include_str!("../../tests/fixtures/hyperliquid_predicted.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let relayed = relayed(predicted);
        assert_eq!(relayed.len(), 3, "Binance and Bybit, not Hyperliquid's own, and no nulls");
        assert_eq!(
            (relayed[2].base.as_str(), relayed[2].funding.map(|f| f.interval_hours)),
            ("PEPE", Some(4.0))
        );
        assert_eq!(relayed[0].venue, PerpVenue::Binance);
        assert_eq!(relayed[0].funding.map(|f| (f.rate, f.interval_hours)), Some((0.0000339, 8.0)));
    }
}
