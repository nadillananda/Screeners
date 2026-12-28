//! Read-only perpetual futures data (ADR 0019): funding, open interest,
//! long/short ratios and liquidations from Binance USDⓈ-M, Bybit, OKX and
//! Hyperliquid, as exchange-neutral types. Only USD-margined perpetuals
//! (USDT pairs, and Hyperliquid's USDC-settled ones) are read.
//!
//! Each part is tested against saved examples of the exchange's answers.
//! Funding, open interest and long/short were also checked against all four
//! exchanges. The Binance and Bybit liquidation streams are labelled "not
//! checked live" until one has been seen to deliver a liquidation.

pub mod binance;
pub mod bybit;
pub mod hyperliquid;
pub mod okx;
pub mod service;

pub use service::{FuturesConfig, OnSamples, run};

use screeners_core::perp_base;

use crate::FeedError;

/// The coin of a `BASEUSDT` symbol, or `None` for other quotes.
pub(crate) fn usdt_base(symbol: &str) -> Option<String> {
    symbol.strip_suffix("USDT").filter(|b| !b.is_empty()).map(perp_base)
}

pub(crate) async fn get_json<T: serde::de::DeserializeOwned>(
    req: reqwest::RequestBuilder,
) -> Result<T, FeedError> {
    Ok(req.send().await?.error_for_status()?.json().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usdt_symbols_name_their_coin() {
        assert_eq!(usdt_base("BTCUSDT").as_deref(), Some("BTC"));
        assert_eq!(usdt_base("1000PEPEUSDT").as_deref(), Some("PEPE"));
        assert_eq!(usdt_base("BTCUSD_PERP"), None);
        assert_eq!(usdt_base("USDT"), None);
    }
}
