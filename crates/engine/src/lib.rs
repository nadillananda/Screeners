//! Live market state for Screeners.
//!
//! [`Engine`] is the only writer. It folds [`MarketEvent`]s into per-pair
//! state and publishes an immutable [`Snapshot`] on a `watch` channel. Each
//! client turns snapshots into messages with its own [`ScreenView`].
//!
//! [`MarketEvent`]: screeners_core::MarketEvent

mod engine;
mod state;
mod view;

pub use engine::{Engine, EngineConfig, Rows, Snapshot, StoredCandle};
pub use view::ScreenView;
