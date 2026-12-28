//! Exchange-neutral market data types.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Exchange {
    Binance,
    Coinbase,
    Kraken,
    Okx,
    Bybit,
}

impl Exchange {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Binance => "binance",
            Self::Coinbase => "coinbase",
            Self::Kraken => "kraken",
            Self::Okx => "okx",
            Self::Bybit => "bybit",
        }
    }
}

impl std::str::FromStr for Exchange {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.trim().to_ascii_lowercase().as_str() {
            "binance" => Self::Binance,
            "coinbase" => Self::Coinbase,
            "kraken" => Self::Kraken,
            "okx" => Self::Okx,
            "bybit" => Self::Bybit,
            other => return Err(format!("unknown exchange `{other}`")),
        })
    }
}

impl fmt::Display for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A tradable spot pair on one exchange.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Pair {
    pub exchange: Exchange,
    pub base: String,
    pub quote: String,
    /// The symbol exactly as the exchange spells it, e.g. `BTCUSDT`.
    pub native: String,
    /// Decimal places of the exchange's price step (tick size), when the
    /// exchange publishes one. Prices are shown with this many decimals.
    #[serde(default)]
    #[ts(optional)]
    pub price_decimals: Option<u8>,
}

impl Pair {
    /// Stable id used across the app, e.g. `binance:BTC-USDT`.
    pub fn id(&self) -> String {
        format!("{}:{}-{}", self.exchange, self.base, self.quote)
    }
}

/// Most decimals we accept from a tick size. Real ones stop around 10.
const MAX_DECIMALS: u8 = 12;

/// Decimal places implied by a price step such as `"0.01000000"` (2),
/// `"0.5"` (1), `"1"` (0) or `"1e-5"` (5). `None` for anything that is not a
/// positive number.
pub fn decimals_from_tick(tick: &str) -> Option<u8> {
    let tick = tick.trim();
    let value: f64 = tick.parse().ok()?;
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    let decimals = if tick.contains(['e', 'E']) {
        let d = (-value.log10()).ceil().max(0.0);
        if d > f64::from(MAX_DECIMALS) {
            return None;
        }
        // In range, so the cast cannot truncate.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let d = d as u8;
        d
    } else {
        match tick.split_once('.') {
            Some((_, frac)) => u8::try_from(frac.trim_end_matches('0').len()).ok()?,
            None => 0,
        }
    };
    (decimals <= MAX_DECIMALS).then_some(decimals)
}

/// Candle timeframe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Interval {
    #[serde(rename = "1m")]
    M1,
    #[serde(rename = "5m")]
    M5,
    #[serde(rename = "15m")]
    M15,
    #[serde(rename = "30m")]
    M30,
    #[serde(rename = "1h")]
    H1,
    #[serde(rename = "4h")]
    H4,
    #[serde(rename = "1d")]
    D1,
    #[serde(rename = "1w")]
    W1,
}

impl Interval {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::M1 => "1m",
            Self::M5 => "5m",
            Self::M15 => "15m",
            Self::M30 => "30m",
            Self::H1 => "1h",
            Self::H4 => "4h",
            Self::D1 => "1d",
            Self::W1 => "1w",
        }
    }

    pub fn millis(self) -> i64 {
        const MIN: i64 = 60_000;
        match self {
            Self::M1 => MIN,
            Self::M5 => 5 * MIN,
            Self::M15 => 15 * MIN,
            Self::M30 => 30 * MIN,
            Self::H1 => 60 * MIN,
            Self::H4 => 240 * MIN,
            Self::D1 => 1_440 * MIN,
            Self::W1 => 10_080 * MIN,
        }
    }

    /// Open time of the bar that contains `t_ms`. Bars line up with the Unix
    /// epoch, except weeks, which start on Monday 00:00 UTC like on most
    /// exchanges (the epoch was a Thursday).
    pub fn bucket_start(self, t_ms: i64) -> i64 {
        const MONDAY: i64 = 4 * 86_400_000;
        let len = self.millis();
        let offset = if self == Self::W1 { MONDAY } else { 0 };
        (t_ms - offset).div_euclid(len) * len + offset
    }
}

impl std::str::FromStr for Interval {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "1m" => Self::M1,
            "5m" => Self::M5,
            "15m" => Self::M15,
            "30m" => Self::M30,
            "1h" => Self::H1,
            "4h" => Self::H4,
            "1d" => Self::D1,
            "1w" => Self::W1,
            other => return Err(format!("unknown interval `{other}`")),
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Candle {
    /// Bar open time, Unix milliseconds.
    #[ts(type = "number")]
    pub open_time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    /// Volume in the base asset.
    pub volume: f64,
    /// Part of `volume` where the buyer took the ask, when the exchange
    /// reports it (Binance does).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub taker_buy_volume: Option<f64>,
}

/// Rolling 24 hour statistics for a pair.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ticker {
    pub last: f64,
    pub open_24h: f64,
    pub high_24h: f64,
    pub low_24h: f64,
    pub base_volume_24h: f64,
    pub quote_volume_24h: f64,
    /// Exchange event time, Unix milliseconds.
    pub event_time: i64,
}

impl Ticker {
    pub fn change_pct(&self) -> f64 {
        if self.open_24h == 0.0 { 0.0 } else { (self.last - self.open_24h) / self.open_24h * 100.0 }
    }
}

/// Numbers about a coin from an outside source (CoinGecko), matched to
/// pairs by base symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CoinInfo {
    /// Upper case, e.g. `BTC`.
    pub symbol: String,
    pub name: String,
    /// US dollars.
    pub market_cap: f64,
    pub rank: u32,
    pub circulating_supply: Option<f64>,
    pub total_supply: Option<f64>,
    pub max_supply: Option<f64>,
}

/// Market-wide numbers from an outside source (CoinGecko).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GlobalNumbers {
    /// Every coin's market cap added up, US dollars.
    pub total_market_cap: f64,
    pub market_cap_change_24h_pct: f64,
    /// Bitcoin's share of the total market cap, percent.
    pub btc_dominance: f64,
    pub eth_dominance: f64,
}

/// The Crypto Fear & Greed Index (alternative.me), 0 (extreme fear) to 100
/// (extreme greed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FearGreed {
    pub value: u8,
    /// The source's own words, e.g. "Extreme Fear".
    pub label: String,
    pub yesterday: Option<u8>,
    /// When the source last updated it, Unix milliseconds.
    #[ts(type = "number")]
    pub updated_at: i64,
}

/// Exchange symbols that differ from the coin's usual symbol. Checked
/// before the general rule in [`coin_for`].
const SYMBOL_ALIASES: &[(&str, &str)] = &[("BEAMX", "BEAM"), ("BTTC", "BTT"), ("RONIN", "RON")];

/// The coin for a pair's base asset: an exact symbol match, a known alias,
/// or the same coin quoted in larger units (`1000SATS`, `1MBABYDOGE`).
pub fn coin_for<'a, S: std::hash::BuildHasher>(
    coins: &'a std::collections::HashMap<String, CoinInfo, S>,
    base: &str,
) -> Option<&'a CoinInfo> {
    if let Some(&(_, symbol)) = SYMBOL_ALIASES.iter().find(|(alias, _)| *alias == base) {
        return coins.get(symbol);
    }
    coins.get(base).or_else(|| {
        let plain = base.strip_prefix("1000").or_else(|| base.strip_prefix("1M"))?;
        coins.get(plain)
    })
}

/// Everything a feed can tell the engine.
#[derive(Debug, Clone, PartialEq)]
pub enum MarketEvent {
    /// Pairs the feed will report on. Sent once per (re)connect.
    Listing(Vec<Pair>),
    Ticker {
        pair_id: String,
        ticker: Ticker,
    },
    /// A live candle update. `closed` is true for the final update of a bar.
    Candle {
        pair_id: String,
        interval: Interval,
        candle: Candle,
        closed: bool,
    },
    /// Closed historical candles, oldest first.
    Backfill {
        pair_id: String,
        interval: Interval,
        candles: Vec<Candle>,
    },
    Status {
        exchange: Exchange,
        connected: bool,
    },
    /// Market cap and supply for the biggest coins, replacing the last list.
    Coins(Vec<CoinInfo>),
    Global(GlobalNumbers),
    FearGreed(FearGreed),
    /// Funding and open interest by coin, replacing the last list.
    Futures(Vec<crate::futures::CoinFutures>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_id_is_stable() {
        let pair = Pair {
            exchange: Exchange::Binance,
            base: "BTC".into(),
            quote: "USDT".into(),
            native: "BTCUSDT".into(),
            price_decimals: Some(2),
        };
        assert_eq!(pair.id(), "binance:BTC-USDT");
    }

    #[test]
    fn coins_match_by_symbol_alias_or_units() {
        let coin = |symbol: &str| CoinInfo {
            symbol: symbol.into(),
            name: symbol.into(),
            market_cap: 1.0,
            rank: 1,
            circulating_supply: None,
            total_supply: None,
            max_supply: None,
        };
        let coins: std::collections::HashMap<String, CoinInfo> =
            ["BTC", "SATS", "BABYDOGE", "BEAM"].map(|s| (s.to_string(), coin(s))).into();
        assert_eq!(coin_for(&coins, "BTC").map(|c| c.symbol.as_str()), Some("BTC"));
        assert_eq!(coin_for(&coins, "1000SATS").map(|c| c.symbol.as_str()), Some("SATS"));
        assert_eq!(coin_for(&coins, "1MBABYDOGE").map(|c| c.symbol.as_str()), Some("BABYDOGE"));
        assert_eq!(coin_for(&coins, "BEAMX").map(|c| c.symbol.as_str()), Some("BEAM"));
        assert!(coin_for(&coins, "NOPE").is_none());
    }

    #[test]
    fn decimals_come_from_the_tick_size() {
        assert_eq!(decimals_from_tick("0.01000000"), Some(2));
        assert_eq!(decimals_from_tick("0.00010000"), Some(4));
        assert_eq!(decimals_from_tick("0.5"), Some(1));
        assert_eq!(decimals_from_tick("1"), Some(0));
        assert_eq!(decimals_from_tick("10.00000000"), Some(0));
        assert_eq!(decimals_from_tick("1e-5"), Some(5));
        assert_eq!(decimals_from_tick(" 0.001 "), Some(3));
        assert_eq!(decimals_from_tick("0"), None);
        assert_eq!(decimals_from_tick("-0.1"), None);
        assert_eq!(decimals_from_tick("abc"), None);
        assert_eq!(decimals_from_tick("0.0000000000001"), None, "more than 12 decimals");
    }

    #[test]
    fn interval_round_trips() {
        for iv in
            [Interval::M1, Interval::M15, Interval::M30, Interval::H4, Interval::D1, Interval::W1]
        {
            assert_eq!(iv.as_str().parse::<Interval>(), Ok(iv));
        }
    }

    #[test]
    fn buckets_line_up_with_exchange_bars() {
        // Saturday 2026-12-26 12:00 UTC.
        let t = 1_798_286_400_000;
        assert_eq!(Interval::H4.bucket_start(t), t);
        assert_eq!(Interval::H4.bucket_start(t + 1), t);
        assert_eq!(Interval::D1.bucket_start(t), t - 12 * 3_600_000);
        // The week started on Monday 2026-12-21 00:00 UTC.
        assert_eq!(Interval::W1.bucket_start(t), 1_797_811_200_000);
        assert_eq!(Interval::W1.bucket_start(1_797_811_200_000), 1_797_811_200_000);
        assert_eq!(Interval::W1.bucket_start(1_797_811_199_999), 1_797_811_200_000 - 604_800_000);
    }

    #[test]
    fn change_pct_handles_zero_open() {
        let t = Ticker {
            last: 10.0,
            open_24h: 0.0,
            high_24h: 0.0,
            low_24h: 0.0,
            base_volume_24h: 0.0,
            quote_volume_24h: 0.0,
            event_time: 0,
        };
        assert_eq!(t.change_pct(), 0.0);
    }
}
