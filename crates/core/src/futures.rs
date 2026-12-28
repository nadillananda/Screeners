//! Read-only market data for perpetual futures (ADR 0019): funding, open
//! interest, long/short ratios and liquidations, by exchange and coin.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Exchanges with futures data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PerpVenue {
    Binance,
    Bybit,
    Okx,
    Hyperliquid,
}

impl PerpVenue {
    pub const ALL: [Self; 4] = [Self::Binance, Self::Bybit, Self::Okx, Self::Hyperliquid];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Binance => "binance",
            Self::Bybit => "bybit",
            Self::Okx => "okx",
            Self::Hyperliquid => "hyperliquid",
        }
    }
}

impl std::str::FromStr for PerpVenue {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|v| v.as_str() == s.trim().to_ascii_lowercase())
            .ok_or_else(|| format!("unknown futures exchange `{s}`"))
    }
}

/// A funding rate as the exchange quotes it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Funding {
    /// Paid each interval, as a fraction (0.0001 is 0.01%). Longs pay
    /// shorts when it is positive.
    pub rate: f64,
    pub interval_hours: f64,
    /// Next payment, Unix milliseconds.
    #[ts(type = "number | null")]
    pub next_at: Option<i64>,
}

impl Funding {
    /// The rate scaled to 8 hours, in percent, so exchanges with different
    /// intervals compare.
    pub fn per_8h_pct(&self) -> f64 {
        if self.interval_hours > 0.0 { self.rate * 8.0 / self.interval_hours * 100.0 } else { 0.0 }
    }
}

/// One coin's perpetual on one exchange.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PerpStat {
    pub venue: PerpVenue,
    /// The coin, e.g. `BTC` (units prefixes like `1000` or `k` removed).
    pub base: String,
    pub funding: Option<Funding>,
    pub open_interest_usd: Option<f64>,
    pub mark: Option<f64>,
    /// Read from another exchange's API (Hyperliquid relays Binance and
    /// Bybit funding) because the exchange itself could not be reached.
    #[serde(default)]
    pub relayed: bool,
}

/// Which positions a liquidation closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LiqSide {
    Long,
    Short,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Liquidation {
    pub venue: PerpVenue,
    pub base: String,
    pub side: LiqSide,
    pub price: f64,
    /// Size in US dollars.
    pub usd: f64,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub at: i64,
}

/// Share of accounts holding longs, from 0 to 100.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LongShort {
    pub venue: PerpVenue,
    pub base: String,
    pub long_pct: f64,
    #[ts(type = "number")]
    pub at: i64,
}

/// Open interest of one coin on one exchange at one time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OiSample {
    pub venue: PerpVenue,
    pub base: String,
    #[ts(type = "number")]
    pub at: i64,
    pub usd: f64,
}

/// How each futures source is doing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceStatus {
    pub venue: PerpVenue,
    /// False for sources written from the exchange's docs that nobody has
    /// run against the real exchange yet.
    pub checked_live: bool,
    /// The same for the liquidation stream on its own.
    pub liquidations_checked_live: bool,
    /// Funding and open interest read on the last try.
    pub ok: bool,
    pub error: Option<String>,
    /// Last good read, Unix milliseconds.
    #[ts(type = "number | null")]
    pub updated_at: Option<i64>,
    /// The liquidation stream is connected (always false for Hyperliquid,
    /// which has no public one).
    pub liquidations: bool,
}

/// Liquidations of one coin over a window, in US dollars.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LiqTotal {
    pub base: String,
    pub long_1h: f64,
    pub short_1h: f64,
    pub long_4h: f64,
    pub short_4h: f64,
    pub long_24h: f64,
    pub short_24h: f64,
}

/// Everything the futures page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FuturesBoard {
    pub stats: Vec<PerpStat>,
    pub coins: Vec<CoinFutures>,
    pub long_short: Vec<LongShort>,
    /// Newest first.
    pub liquidations: Vec<Liquidation>,
    pub liquidation_totals: Vec<LiqTotal>,
    pub sources: Vec<SourceStatus>,
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// One coin across exchanges, as the screener and the futures page show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CoinFutures {
    pub base: String,
    /// Mean over the exchanges that have it, as an 8h rate in percent.
    pub funding_8h_pct: Option<f64>,
    /// Added up over the exchanges that have it.
    pub open_interest_usd: Option<f64>,
    pub oi_change_1h_pct: Option<f64>,
    pub oi_change_4h_pct: Option<f64>,
    pub oi_change_24h_pct: Option<f64>,
}

/// The coin behind a futures symbol's base: `1000PEPE`, `1MBABYDOGE` and
/// Hyperliquid's `kPEPE` are all quoted in larger units of the same coin.
pub fn perp_base(raw: &str) -> String {
    let raw = raw.trim();
    let plain = raw
        .strip_prefix("1000000")
        .or_else(|| raw.strip_prefix("1000"))
        .or_else(|| raw.strip_prefix("1M"))
        .or_else(|| {
            raw.strip_prefix('k').filter(|r| r.starts_with(|c: char| c.is_ascii_uppercase()))
        })
        .filter(|r| !r.is_empty())
        .unwrap_or(raw);
    plain.to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bases_drop_unit_prefixes() {
        assert_eq!(perp_base("BTC"), "BTC");
        assert_eq!(perp_base("1000PEPE"), "PEPE");
        assert_eq!(perp_base("kPEPE"), "PEPE");
        assert_eq!(perp_base("1MBABYDOGE"), "BABYDOGE");
        assert_eq!(perp_base("KAITO"), "KAITO", "an upper-case K is part of the name");
        assert_eq!(perp_base("1000"), "1000");
    }

    #[test]
    fn funding_compares_as_an_8h_rate() {
        let hourly = Funding { rate: 0.00001, interval_hours: 1.0, next_at: None };
        let eight = Funding { rate: 0.0001, interval_hours: 8.0, next_at: None };
        assert!((hourly.per_8h_pct() - 0.008).abs() < 1e-12);
        assert!((eight.per_8h_pct() - 0.01).abs() < 1e-12);
        assert_eq!("OKX".parse::<PerpVenue>(), Ok(PerpVenue::Okx));
    }
}
