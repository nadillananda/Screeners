//! Shared building blocks for Screeners.
//!
//! This crate has no I/O on purpose: no network, no clock, no disk. Everything
//! here is plain data and math so it can be unit tested quickly and compiled
//! to WebAssembly later.

pub mod coins;
pub mod futures;
pub mod indicators;
pub mod market;
pub mod metrics;
pub mod patch;
pub mod protocol;
pub mod screen;
pub mod summary;

pub use coins::by_coin;
pub use futures::{
    CoinFutures, Funding, FuturesBoard, LiqSide, LiqTotal, Liquidation, LongShort, OiSample,
    PerpStat, PerpVenue, SourceStatus, perp_base,
};
pub use market::{
    Candle, CoinInfo, Exchange, FearGreed, GlobalNumbers, Interval, MarketEvent, Pair, Ticker,
    coin_for, decimals_from_tick,
};
pub use patch::{FieldSet, RowPatch};
pub use protocol::{
    AlertEvent, AlertKind, CandleStream, ClientMessage, ErrorCode, MAX_CANDLE_STREAMS, OrderBook,
    ServerMessage, TradePrint,
};
pub use screen::{
    Condition, Field, Row, Rule, STABLE_BASES, Screen, ScreenError, Sort, SortDir, is_stable_base,
};
pub use summary::{MarketSummary, Quote, summarize};
