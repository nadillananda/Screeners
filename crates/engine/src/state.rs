//! Per-pair state: latest ticker, open bar and streaming indicators.

use std::collections::VecDeque;

use screeners_core::indicators::{Atr, Ema, Rsi, Sma};
use screeners_core::{Candle, Exchange, Pair, Row, Ticker};

/// Closed bars kept per pair. Enough for a chart preview later on.
const HISTORY: usize = 500;

pub(crate) struct PairState {
    pair: Pair,
    id: String,
    ticker: Option<Ticker>,
    open_bar: Option<Candle>,
    last_closed: i64,
    history: VecDeque<Candle>,
    ema20: Ema,
    ema50: Ema,
    rsi14: Rsi,
    atr14: Atr,
    vol20: Sma,
    updated_at: i64,
}

impl PairState {
    pub(crate) fn new(pair: Pair) -> Self {
        Self {
            id: pair.id(),
            pair,
            ticker: None,
            open_bar: None,
            last_closed: i64::MIN,
            history: VecDeque::with_capacity(HISTORY),
            ema20: Ema::new(20),
            ema50: Ema::new(50),
            rsi14: Rsi::new(14),
            atr14: Atr::new(14),
            vol20: Sma::new(20),
            updated_at: 0,
        }
    }

    pub(crate) fn on_ticker(&mut self, ticker: Ticker) {
        self.updated_at = self.updated_at.max(ticker.event_time);
        self.ticker = Some(ticker);
    }

    pub(crate) fn on_candle(&mut self, candle: Candle, closed: bool, now: i64) {
        self.updated_at = self.updated_at.max(now);
        if closed {
            self.close_bar(candle);
        } else if candle.open_time > self.last_closed {
            self.open_bar = Some(candle);
        }
    }

    pub(crate) fn on_backfill(&mut self, candles: &[Candle]) {
        for c in candles {
            self.close_bar(*c);
        }
    }

    /// Feeds a closed bar to the indicators. Bars at or before the last one
    /// we saw are ignored, which makes repeated backfills after a reconnect
    /// safe.
    fn close_bar(&mut self, candle: Candle) {
        if candle.open_time <= self.last_closed {
            return;
        }
        self.last_closed = candle.open_time;
        if self.open_bar.is_some_and(|b| b.open_time <= candle.open_time) {
            self.open_bar = None;
        }
        self.ema20.push(candle.close);
        self.ema50.push(candle.close);
        self.rsi14.push(candle.close);
        self.atr14.push(&candle);
        self.vol20.push(candle.volume);
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(candle);
    }

    /// Builds a table row. Pairs without a ticker yet are skipped, and so
    /// are dead ones: no price, or nothing traded in 24 hours.
    ///
    /// Indicators use the open bar's close as a live preview, so values move
    /// with the price instead of jumping once per bar. `connected` lists the
    /// exchanges whose feed is up; rows from any other exchange are stale.
    pub(crate) fn row(&self, connected: &[Exchange]) -> Option<Row> {
        let t = self.ticker.filter(|t| t.last > 0.0 && t.quote_volume_24h > 0.0)?;
        let price = t.last;
        let live = self.open_bar.map(|b| b.close);
        let ema_dist = |ema: &Ema| {
            live.and_then(|c| ema.peek(c))
                .or(ema.value())
                .filter(|e| *e != 0.0)
                .map(|e| (price - e) / e * 100.0)
        };
        Some(Row {
            id: self.id.clone(),
            exchange: self.pair.exchange,
            base: self.pair.base.clone(),
            quote: self.pair.quote.clone(),
            price,
            price_decimals: self.pair.price_decimals,
            change_24h_pct: t.change_pct(),
            quote_volume_24h: t.quote_volume_24h,
            rsi14: live.and_then(|c| self.rsi14.peek(c)).or(self.rsi14.value()),
            ema20_dist_pct: ema_dist(&self.ema20),
            ema50_dist_pct: ema_dist(&self.ema50),
            atr14_pct: self.atr14.value().filter(|_| price != 0.0).map(|a| a / price * 100.0),
            rel_volume: match (self.open_bar, self.vol20.value()) {
                (Some(bar), Some(avg)) if avg > 0.0 => Some(bar.volume / avg),
                _ => None,
            },
            stale: !connected.contains(&self.pair.exchange),
            updated_at: self.updated_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: &[Exchange] = &[Exchange::Binance];

    fn pair() -> Pair {
        Pair {
            exchange: Exchange::Binance,
            base: "BTC".into(),
            quote: "USDT".into(),
            native: "BTCUSDT".into(),
            price_decimals: Some(2),
        }
    }

    fn candle(t: i64, close: f64) -> Candle {
        Candle {
            open_time: t,
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 10.0,
        }
    }

    #[test]
    fn no_row_without_ticker() {
        assert!(PairState::new(pair()).row(UP).is_none());
    }

    #[test]
    fn dead_pairs_have_no_row() {
        let mut s = PairState::new(pair());
        let ticker = Ticker {
            last: 0.0,
            open_24h: 0.0,
            high_24h: 0.0,
            low_24h: 0.0,
            base_volume_24h: 0.0,
            quote_volume_24h: 0.0,
            event_time: 1,
        };
        s.on_ticker(ticker);
        assert!(s.row(UP).is_none(), "zero price");
        s.on_ticker(Ticker { last: 2.0, ..ticker });
        assert!(s.row(UP).is_none(), "nothing traded in 24h");
        s.on_ticker(Ticker { last: 2.0, quote_volume_24h: 10.0, ..ticker });
        assert_eq!(s.row(UP).map(|r| r.price_decimals), Some(Some(2)));
    }

    #[test]
    fn repeated_backfill_is_ignored() {
        let mut s = PairState::new(pair());
        let bars: Vec<_> = (0..60).map(|i| candle(i, 100.0 + i as f64)).collect();
        s.on_backfill(&bars);
        s.on_backfill(&bars);
        assert_eq!(s.history.len(), 60);
    }

    #[test]
    fn indicators_appear_after_warmup() {
        let mut s = PairState::new(pair());
        s.on_ticker(Ticker {
            last: 160.0,
            open_24h: 100.0,
            high_24h: 161.0,
            low_24h: 99.0,
            base_volume_24h: 1.0,
            quote_volume_24h: 160.0,
            event_time: 1,
        });
        assert_eq!(s.row(UP).and_then(|r| r.rsi14), None);
        let bars: Vec<_> = (0..60).map(|i| candle(i, 100.0 + i as f64)).collect();
        s.on_backfill(&bars);
        s.on_candle(candle(60, 160.0), false, 2);
        let row = s.row(UP).unwrap_or_else(|| panic!("row expected"));
        assert!(!row.stale);
        assert_eq!(row.change_24h_pct, 60.0);
        // Every bar closed higher, so RSI pins at 100.
        assert_eq!(row.rsi14, Some(100.0));
        assert!(row.ema20_dist_pct.is_some_and(|v| v > 0.0));
        assert_eq!(row.rel_volume, Some(1.0));
        assert!(s.row(&[]).is_some_and(|r| r.stale), "feed down means stale");
    }
}
