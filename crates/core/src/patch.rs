//! Rows as sent to one client: only the fields it shows, and in a delta only
//! the ones that changed. Clients keep their copy of each row and lay
//! patches over it.

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::market::Exchange;
use crate::screen::{Field, Row};

/// The optional fields a client wants, one bit per [`Field`]. Identity, price,
/// 24h change, 24h volume, the stale flag and the update time always go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldSet(u64);

impl FieldSet {
    pub const ALL: Self = Self(u64::MAX);

    /// The fields a screen lists; an empty list means all of them.
    pub fn of(fields: &[Field]) -> Self {
        if fields.is_empty() { Self::ALL } else { Self(fields.iter().fold(0, |m, f| m | f.bit())) }
    }

    pub fn has(self, field: Field) -> bool {
        self.0 & field.bit() != 0
    }
}

/// A row, or part of one. `id` is always set; any other field that is
/// missing keeps the value the client already has. Nullable fields are
/// sent as `null` when the value went away (an indicator lost its data).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RowPatch {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub exchange: Option<Exchange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub price: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub price_decimals: Option<Option<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub change_24h_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quote_volume_24h: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub rsi14: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub ema20_dist_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub ema50_dist_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub atr14_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub rel_volume: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub change_1h_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub change_4h_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub change_7d_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub change_30d_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub rsi14_15m: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub rsi14_4h: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub rsi14_1d: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub ema50_1d_dist_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub ema200_1d_dist_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub buy_share_1h: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub buy_share_24h: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub market_cap: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub market_cap_rank: Option<Option<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub markets: Option<Option<u16>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub price_gap_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub funding_8h_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub open_interest_usd: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    #[ts(optional)]
    pub oi_change_24h_pct: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stale: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub updated_at: Option<i64>,
}

/// A field that is there, even as `null`, becomes `Some`. Missing fields
/// fall back to the default, `None`.
fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

impl RowPatch {
    /// Everything a client with `fields` shows.
    pub fn full(row: &Row, fields: FieldSet) -> Self {
        let mut patch = Self {
            id: row.id.clone(),
            exchange: Some(row.exchange),
            base: Some(row.base.clone()),
            quote: Some(row.quote.clone()),
            price: Some(row.price),
            price_decimals: Some(row.price_decimals),
            change_24h_pct: Some(row.change_24h_pct),
            quote_volume_24h: Some(row.quote_volume_24h),
            markets: Some(row.markets),
            stale: Some(row.stale),
            updated_at: Some(row.updated_at),
            ..Self::default()
        };
        patch.metrics(None, row, fields);
        patch
    }

    /// What changed between `prev` and `row`, for a client with `fields`.
    pub fn diff(prev: &Row, row: &Row, fields: FieldSet) -> Self {
        let mut patch =
            Self { id: row.id.clone(), updated_at: Some(row.updated_at), ..Self::default() };
        if prev.price != row.price {
            patch.price = Some(row.price);
        }
        if prev.price_decimals != row.price_decimals {
            patch.price_decimals = Some(row.price_decimals);
        }
        if prev.change_24h_pct != row.change_24h_pct {
            patch.change_24h_pct = Some(row.change_24h_pct);
        }
        if prev.quote_volume_24h != row.quote_volume_24h {
            patch.quote_volume_24h = Some(row.quote_volume_24h);
        }
        if prev.stale != row.stale {
            patch.stale = Some(row.stale);
        }
        if prev.markets != row.markets {
            patch.markets = Some(row.markets);
        }
        patch.metrics(Some(prev), row, fields);
        patch
    }

    /// The optional fields: all wanted ones, or with `prev` only the wanted
    /// ones that changed.
    fn metrics(&mut self, prev: Option<&Row>, row: &Row, fields: FieldSet) {
        macro_rules! metric {
            ($name:ident, $field:ident) => {
                if fields.has(Field::$field) && prev.is_none_or(|p| p.$name != row.$name) {
                    self.$name = Some(row.$name);
                }
            };
        }
        metric!(rsi14, Rsi14);
        metric!(ema20_dist_pct, Ema20DistPct);
        metric!(ema50_dist_pct, Ema50DistPct);
        metric!(atr14_pct, Atr14Pct);
        metric!(rel_volume, RelVolume);
        metric!(change_1h_pct, Change1hPct);
        metric!(change_4h_pct, Change4hPct);
        metric!(change_7d_pct, Change7dPct);
        metric!(change_30d_pct, Change30dPct);
        metric!(rsi14_15m, Rsi14M15);
        metric!(rsi14_4h, Rsi14H4);
        metric!(rsi14_1d, Rsi14D1);
        metric!(ema50_1d_dist_pct, Ema50D1DistPct);
        metric!(ema200_1d_dist_pct, Ema200D1DistPct);
        metric!(buy_share_1h, BuyShare1h);
        metric!(buy_share_24h, BuyShare24h);
        metric!(market_cap, MarketCap);
        metric!(market_cap_rank, MarketCapRank);
        metric!(price_gap_pct, PriceGapPct);
        metric!(funding_8h_pct, Funding8hPct);
        metric!(open_interest_usd, OpenInterestUsd);
        metric!(oi_change_24h_pct, OiChange24hPct);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Row {
        Row {
            id: "binance:BTC-USDT".into(),
            exchange: Exchange::Binance,
            base: "BTC".into(),
            quote: "USDT".into(),
            price: 100.0,
            price_decimals: Some(2),
            change_24h_pct: 1.0,
            quote_volume_24h: 5.0,
            rsi14: Some(50.0),
            ema20_dist_pct: Some(1.0),
            ema50_dist_pct: Some(2.0),
            atr14_pct: Some(3.0),
            rel_volume: Some(1.5),
            change_1h_pct: None,
            change_4h_pct: None,
            change_7d_pct: None,
            change_30d_pct: None,
            rsi14_15m: None,
            rsi14_4h: None,
            rsi14_1d: None,
            ema50_1d_dist_pct: None,
            ema200_1d_dist_pct: None,
            buy_share_1h: None,
            buy_share_24h: None,
            market_cap: None,
            market_cap_rank: None,
            markets: None,
            price_gap_pct: None,
            funding_8h_pct: None,
            open_interest_usd: None,
            oi_change_24h_pct: None,
            stale: false,
            updated_at: 1,
        }
    }

    fn keys(patch: &RowPatch) -> Vec<String> {
        let value = serde_json::to_value(patch).unwrap_or_default();
        let mut keys: Vec<String> =
            value.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        keys.sort();
        keys
    }

    #[test]
    fn a_full_patch_with_every_field_has_every_row_key() {
        let row = row();
        let mut row_keys: Vec<String> = serde_json::to_value(&row)
            .unwrap_or_default()
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        row_keys.sort();
        assert_eq!(
            keys(&RowPatch::full(&row, FieldSet::ALL)),
            row_keys,
            "RowPatch must mirror Row"
        );
    }

    #[test]
    fn only_asked_for_fields_go_out() {
        let patch = RowPatch::full(&row(), FieldSet::of(&[Field::Rsi14]));
        assert_eq!(patch.rsi14, Some(Some(50.0)));
        assert_eq!(patch.ema20_dist_pct, None, "not shown, not sent");
        assert_eq!(patch.price, Some(100.0), "always sent");
    }

    #[test]
    fn a_diff_carries_only_changes() {
        let prev = row();
        let mut next = row();
        next.price = 101.0;
        next.rsi14 = None;
        next.atr14_pct = Some(9.0);
        next.updated_at = 2;
        let patch =
            RowPatch::diff(&prev, &next, FieldSet::of(&[Field::Rsi14, Field::Ema20DistPct]));
        assert_eq!(keys(&patch), ["id", "price", "rsi14", "updated_at"]);
        assert_eq!(patch.rsi14, Some(None), "a value that went away is sent as null");
        let json = serde_json::to_string(&patch).unwrap_or_default();
        assert!(json.contains(r#""rsi14":null"#), "{json}");
        let back: RowPatch = serde_json::from_str(&json).unwrap_or_default();
        assert_eq!(back, patch, "null and missing stay apart on the way back");
    }

    #[test]
    fn msgpack_keeps_null_apart_from_missing() {
        let mut next = row();
        next.rsi14 = None;
        let patch = RowPatch::diff(&row(), &next, FieldSet::ALL);
        let bytes = rmp_serde::to_vec_named(&patch).unwrap_or_default();
        let back: RowPatch = rmp_serde::from_slice(&bytes).unwrap_or_default();
        assert_eq!(back.rsi14, Some(None));
        assert_eq!(back.price, None);
    }
}
