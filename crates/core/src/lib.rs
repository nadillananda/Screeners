//! Shared building blocks for Screeners.
//!
//! This crate has no I/O on purpose: no network, no clock, no disk. Everything
//! here is plain data and math so it can be unit tested quickly and compiled
//! to WebAssembly later.

pub mod indicators;
pub mod market;
pub mod protocol;
pub mod screen;
pub mod summary;

pub use market::{Candle, Exchange, Interval, MarketEvent, Pair, Ticker};
pub use protocol::{AlertEvent, AlertKind, ClientMessage, ErrorCode, ServerMessage};
pub use screen::{Condition, Field, Row, Rule, Screen, ScreenError, Sort, SortDir};
pub use summary::{MarketSummary, Quote, summarize};
