//! Streaming technical indicators.
//!
//! Each indicator takes one value at a time with `push` and keeps only what
//! it needs, so memory stays flat no matter how long the app runs. Where it
//! makes sense, `peek` answers "what would the value be if this were the next
//! close?" without changing state. The engine uses `peek` to show a live value
//! for the bar that is still open.
//!
//! All indicators return `None` until they have enough data.

mod atr;
mod ema;
mod rsi;
mod sma;

pub use atr::Atr;
pub use ema::Ema;
pub use rsi::Rsi;
pub use sma::Sma;

#[cfg(test)]
pub(crate) const SAMPLE_CLOSES: [f64; 20] = [
    44.34, 44.09, 44.15, 43.61, 44.33, 44.83, 45.10, 45.42, 45.84, 46.08, 45.89, 46.03, 45.61,
    46.28, 46.28, 46.00, 46.03, 46.41, 46.22, 45.64,
];

#[cfg(test)]
pub(crate) fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-3, "expected {expected}, got {actual}");
}
