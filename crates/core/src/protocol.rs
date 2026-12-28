//! Messages exchanged over the `/ws` WebSocket.
//!
//! Frames are MessagePack maps with named fields. Every message carries a
//! `type` tag. TypeScript definitions are generated from these types; run
//! `make types` after changing anything here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::market::{Candle, Interval};
use crate::patch::RowPatch;
use crate::screen::{Row, Screen};
use crate::summary::MarketSummary;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ClientMessage {
    /// Start (or replace) the client's screen.
    Subscribe {
        screen: Screen,
    },
    Unsubscribe,
    /// Follow one live candle feed, replacing any others.
    WatchCandles {
        pair_id: String,
        interval: Interval,
    },
    /// Follow these candle feeds, replacing any others: several charts on
    /// one page, or lines compared on a chart. At most `MAX_CANDLE_STREAMS`.
    WatchCandlesSet {
        streams: Vec<CandleStream>,
    },
    UnwatchCandles,
    /// Follow one pair's live order book and large trades, replacing any
    /// earlier choice. `pair_id: None` stops. Trades smaller than
    /// `min_quote` (in the quote asset) are left out.
    WatchDepth {
        pair_id: Option<String>,
        book: bool,
        trades: bool,
        min_quote: f64,
    },
    Ping,
}

/// The top of one pair's order book: (price, size) levels, best first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OrderBook {
    pub bids: Vec<[f64; 2]>,
    pub asks: Vec<[f64; 2]>,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub at: i64,
}

/// One trade on the tape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradePrint {
    pub price: f64,
    /// In the base asset.
    pub qty: f64,
    /// The seller took the bid (a market sell).
    pub sell: bool,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub at: i64,
}

/// Most candle feeds one connection may follow at once.
pub const MAX_CANDLE_STREAMS: usize = 8;

/// One live candle feed: a pair on a timeframe.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CandleStream {
    pub pair_id: String,
    pub interval: Interval,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ServerMessage {
    /// Full result for the current screen. Replaces whatever the client had.
    /// Each row carries every field the screen asked for.
    Snapshot {
        #[ts(type = "number")]
        seq: u64,
        total: u32,
        rows: Vec<RowPatch>,
    },
    /// Changes since the previous message.
    Delta {
        #[ts(type = "number")]
        seq: u64,
        total: u32,
        /// Row ids in display order. Only sent when the order changed.
        order: Option<Vec<String>>,
        /// New rows in full, and changed rows with only what changed.
        upserts: Vec<RowPatch>,
        /// Ids of rows that no longer match.
        removed: Vec<String>,
    },
    /// Live update for the watched chart. `closed` marks the final update of
    /// a bar; until then the same bar is sent again as it changes.
    Candle {
        pair_id: String,
        interval: Interval,
        candle: Candle,
        closed: bool,
    },
    /// The live candle feed had a gap (upstream reconnect). The client
    /// should reload recent history for the watched chart.
    ResyncCandles {
        pair_id: String,
        interval: Interval,
    },
    /// Latest table row for the watched chart's pair, for the chart header.
    PairRow {
        /// Boxed: a row is much bigger than the other messages.
        row: Box<Row>,
    },
    /// Market-wide numbers. Sent on connect and when they change, at most
    /// every couple of seconds.
    Summary {
        summary: MarketSummary,
    },
    /// The watched pair's order book, at most four times a second.
    Book {
        pair_id: String,
        book: OrderBook,
    },
    /// Trades on the watched pair at or above the size asked for, oldest first.
    Trades {
        pair_id: String,
        trades: Vec<TradePrint>,
    },
    /// A coin entered or left one of the signed-in user's alert screens.
    Alert {
        alert: AlertEvent,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
    /// Answers a ping with the server's clock (Unix milliseconds), so a
    /// client can measure delay from the exchange (PRD 0.4 D2).
    Pong {
        #[ts(type = "number")]
        now: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AlertEvent {
    pub alert_id: String,
    pub screen_name: String,
    pub pair_id: String,
    pub kind: AlertKind,
    pub price: f64,
    /// Unix milliseconds.
    #[ts(type = "number")]
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AlertKind {
    Enter,
    Leave,
}

impl AlertKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Leave => "leave",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    BadMessage,
    InvalidScreen,
    RateLimited,
    UnknownPair,
    Unavailable,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::Exchange;
    use crate::screen::{Field, Sort, SortDir};

    #[test]
    fn msgpack_round_trip() {
        let msg = ClientMessage::Subscribe {
            screen: Screen {
                quotes: vec!["USDT".into()],
                exchanges: vec![Exchange::Kraken],
                search: Some("btc".into()),
                sort: Sort { field: Field::Change24hPct, dir: SortDir::Desc },
                limit: 50,
                hide_stables: true,
                ..Screen::default()
            },
        };
        let bytes = rmp_serde::to_vec_named(&msg).unwrap_or_default();
        let back: ClientMessage = rmp_serde::from_slice(&bytes).unwrap_or(ClientMessage::Ping);
        assert_eq!(back, msg);
    }

    #[test]
    fn json_uses_type_tag() {
        let json = serde_json::to_string(&ServerMessage::Pong { now: 5 }).unwrap_or_default();
        assert_eq!(json, r#"{"type":"pong","now":5}"#);
    }
}
