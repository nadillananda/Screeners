//! Per-pair state: latest ticker, candles on several timeframes, and the
//! indicators the table shows.
//!
//! - The table timeframe (1h by default) comes from a live stream. Its
//!   indicators use the open bar's close as a live preview.
//! - 1-minute bars, also live, give the 1-hour change and buy share.
//! - 15m, 4h and 1d bars arrive over REST just after each one closes. Their
//!   indicators use the live price as the close of the bar still open.

use std::collections::{HashMap, VecDeque};

use screeners_core::indicators::{Atr, Ema, Rsi, Sma};
use screeners_core::{
    Candle, CoinFutures, CoinInfo, Exchange, Interval, Pair, Row, Ticker, coin_for, perp_base,
};

/// Closed bars kept on the table timeframe: enough for the 7-day change.
const HISTORY: usize = 500;
/// 1-minute bars kept: an hour and a few more, so the bar that closed an
/// hour ago is always there.
const MINUTES: usize = 64;
/// Recent closes kept on the polled timeframes, for the change columns.
const POLLED_CLOSES: usize = 40;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

/// One timeframe fed by REST refreshes, with its RSI and optional EMAs.
struct Series {
    interval: Interval,
    last_closed: i64,
    /// (close time, close) of recent bars, oldest first.
    closes: VecDeque<(i64, f64)>,
    rsi14: Rsi,
    emas: Option<(Ema, Ema)>,
}

impl Series {
    fn new(interval: Interval) -> Self {
        Self {
            interval,
            last_closed: i64::MIN,
            closes: VecDeque::new(),
            rsi14: Rsi::new(14),
            emas: None,
        }
    }

    /// Also tracks the 50- and 200-bar EMAs.
    fn with_emas(self) -> Self {
        Self { emas: Some((Ema::new(50), Ema::new(200))), ..self }
    }

    /// Bars at or before the last one seen are ignored, so refreshes that
    /// overlap are safe.
    fn push(&mut self, c: &Candle) {
        if c.open_time <= self.last_closed {
            return;
        }
        self.last_closed = c.open_time;
        self.rsi14.push(c.close);
        if let Some((e50, e200)) = &mut self.emas {
            e50.push(c.close);
            e200.push(c.close);
        }
        if self.closes.len() == POLLED_CLOSES {
            self.closes.pop_front();
        }
        self.closes.push_back((c.open_time + self.interval.millis(), c.close));
    }

    fn rsi(&self, price: f64) -> Option<f64> {
        self.rsi14.peek(price).or(self.rsi14.value())
    }

    fn close_before(&self, now: i64, window: i64) -> Option<f64> {
        let step = self.interval.millis();
        self.closes
            .iter()
            .rev()
            .map(|&(close_time, close)| (close_time - step, close))
            .find(|&(open_time, _)| open_time + step <= now - window)
            .filter(|&(open_time, _)| contiguous(open_time, step, now - window))
            .map(|(_, close)| close)
    }
}

/// True when a bar opening at `open_time` is the last one to close by
/// `cutoff`, not an older one left over from before a gap in the data.
fn contiguous(open_time: i64, step: i64, cutoff: i64) -> bool {
    open_time + 2 * step > cutoff
}

/// Close of the newest bar (oldest first) that closed at least `window`
/// before `now`. `None` when the bars do not reach back that far or have a
/// gap there.
fn close_before<'a>(
    bars: impl DoubleEndedIterator<Item = &'a Candle>,
    interval: Interval,
    now: i64,
    window: i64,
) -> Option<f64> {
    let (step, cutoff) = (interval.millis(), now - window);
    bars.rev()
        .find(|c| c.open_time + step <= cutoff)
        .filter(|c| contiguous(c.open_time, step, cutoff))
        .map(|c| c.close)
}

/// Taker buy volume as a percent of all volume, over bars that opened at or
/// after `since`. `None` if any of them lacks taker volume.
fn buy_share<'a>(bars: impl Iterator<Item = &'a Candle>, since: i64) -> Option<f64> {
    let (mut buy, mut all) = (0.0, 0.0);
    for c in bars.filter(|c| c.open_time >= since) {
        buy += c.taker_buy_volume?;
        all += c.volume;
    }
    (all > 0.0).then_some(buy / all * 100.0)
}

/// Numbers about coins from outside the spot feeds.
#[derive(Default)]
pub(crate) struct Outside {
    pub coins: HashMap<String, CoinInfo>,
    /// By coin, with unit prefixes removed (see `perp_base`).
    pub futures: HashMap<String, CoinFutures>,
}

pub(crate) struct PairState {
    pub(crate) pair: Pair,
    id: String,
    ticker: Option<Ticker>,
    /// The table timeframe.
    main: Interval,
    open_bar: Option<Candle>,
    last_closed: i64,
    history: VecDeque<Candle>,
    ema20: Ema,
    ema50: Ema,
    rsi14: Rsi,
    atr14: Atr,
    vol20: Sma,
    /// Closed 1-minute bars, oldest first, and the one still open.
    minutes: VecDeque<Candle>,
    minute_open: Option<Candle>,
    m15: Series,
    h4: Series,
    d1: Series,
    updated_at: i64,
}

impl PairState {
    pub(crate) fn new(pair: Pair, main: Interval) -> Self {
        Self {
            id: pair.id(),
            pair,
            ticker: None,
            main,
            open_bar: None,
            last_closed: i64::MIN,
            history: VecDeque::new(),
            ema20: Ema::new(20),
            ema50: Ema::new(50),
            rsi14: Rsi::new(14),
            atr14: Atr::new(14),
            vol20: Sma::new(20),
            minutes: VecDeque::new(),
            minute_open: None,
            m15: Series::new(Interval::M15),
            h4: Series::new(Interval::H4),
            d1: Series::new(Interval::D1).with_emas(),
            updated_at: 0,
        }
    }

    pub(crate) fn on_ticker(&mut self, ticker: Ticker) {
        self.updated_at = self.updated_at.max(ticker.event_time);
        self.ticker = Some(ticker);
    }

    pub(crate) fn on_candle(&mut self, interval: Interval, candle: Candle, closed: bool, now: i64) {
        self.updated_at = self.updated_at.max(now);
        if interval == self.main {
            if closed {
                self.close_bar(candle);
            } else if candle.open_time > self.last_closed {
                self.open_bar = Some(candle);
            }
        } else if interval == Interval::M1 {
            if closed {
                self.close_minute(candle);
            } else if self.minutes.back().is_none_or(|b| candle.open_time > b.open_time) {
                self.minute_open = Some(candle);
            }
        } else if let Some(series) = self.series(interval).filter(|_| closed) {
            series.push(&candle);
        }
    }

    pub(crate) fn on_backfill(&mut self, interval: Interval, candles: &[Candle]) {
        for c in candles {
            if interval == self.main {
                self.close_bar(*c);
            } else if interval == Interval::M1 {
                self.close_minute(*c);
            } else if let Some(series) = self.series(interval) {
                series.push(c);
            }
        }
    }

    fn series(&mut self, interval: Interval) -> Option<&mut Series> {
        match interval {
            Interval::M15 => Some(&mut self.m15),
            Interval::H4 => Some(&mut self.h4),
            Interval::D1 => Some(&mut self.d1),
            _ => None,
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

    fn close_minute(&mut self, candle: Candle) {
        if self.minutes.back().is_some_and(|b| candle.open_time <= b.open_time) {
            return;
        }
        if self.minute_open.is_some_and(|o| o.open_time <= candle.open_time) {
            self.minute_open = None;
        }
        if self.minutes.len() == MINUTES {
            self.minutes.pop_front();
        }
        self.minutes.push_back(candle);
    }

    /// Builds a table row. Pairs without a ticker yet are skipped, and so
    /// are dead ones: no price, or nothing traded in 24 hours.
    ///
    /// Indicators use the open bar's close (or the live price) as a preview,
    /// so values move with the price instead of jumping once per bar.
    /// `connected` lists the exchanges whose feed is up; rows from any other
    /// exchange are stale. `now` is Unix milliseconds. `outside` gives market
    /// cap and rank, and futures numbers, by coin.
    pub(crate) fn row(&self, connected: &[Exchange], now: i64, outside: &Outside) -> Option<Row> {
        let coins = &outside.coins;
        let t = self.ticker.filter(|t| t.last > 0.0 && t.quote_volume_24h > 0.0)?;
        let price = t.last;
        let coin = coin_for(coins, &self.pair.base);
        let perp = outside.futures.get(&perp_base(&self.pair.base));
        let live = self.open_bar.map(|b| b.close);
        let pct_from =
            |base: Option<f64>| base.filter(|b| *b != 0.0).map(|b| (price - b) / b * 100.0);
        let ema_dist = |ema: &Ema| pct_from(live.and_then(|c| ema.peek(c)).or(ema.value()));
        let daily_ema = |pick: fn(&(Ema, Ema)) -> &Ema| {
            self.d1.emas.as_ref().map(pick).and_then(|e| e.peek(price).or(e.value()))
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
            change_1h_pct: pct_from(close_before(self.minutes.iter(), Interval::M1, now, HOUR)),
            change_4h_pct: pct_from(self.m15.close_before(now, 4 * HOUR)),
            change_7d_pct: pct_from(close_before(self.history.iter(), self.main, now, 7 * DAY)),
            change_30d_pct: pct_from(self.d1.close_before(now, 30 * DAY)),
            rsi14_15m: self.m15.rsi(price),
            rsi14_4h: self.h4.rsi(price),
            rsi14_1d: self.d1.rsi(price),
            ema50_1d_dist_pct: pct_from(daily_ema(|e| &e.0)),
            ema200_1d_dist_pct: pct_from(daily_ema(|e| &e.1)),
            buy_share_1h: buy_share(self.minutes.iter().chain(&self.minute_open), now - HOUR),
            buy_share_24h: buy_share(self.history.iter().chain(&self.open_bar), now - DAY),
            market_cap: coin.map(|c| c.market_cap),
            market_cap_rank: coin.map(|c| c.rank),
            markets: None,
            price_gap_pct: None,
            funding_8h_pct: perp.and_then(|f| f.funding_8h_pct),
            open_interest_usd: perp.and_then(|f| f.open_interest_usd),
            oi_change_24h_pct: perp.and_then(|f| f.oi_change_24h_pct),
            stale: !connected.contains(&self.pair.exchange),
            updated_at: self.updated_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: &[Exchange] = &[Exchange::Binance];
    /// Saturday 2026-12-26 12:00 UTC, on every bar boundary we use.
    const NOON: i64 = 1_798_286_400_000;
    const MIN: i64 = 60_000;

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
            taker_buy_volume: None,
        }
    }

    fn ticker(last: f64) -> Ticker {
        Ticker {
            last,
            open_24h: 100.0,
            high_24h: last,
            low_24h: 99.0,
            base_volume_24h: 1.0,
            quote_volume_24h: 160.0,
            event_time: 1,
        }
    }

    /// `n` bars of `interval` ending with the one that closed at `end`.
    fn bars(interval: Interval, n: i64, end: i64, close: impl Fn(i64) -> f64) -> Vec<Candle> {
        let step = interval.millis();
        (0..n).map(|i| candle(end - (n - i) * step, close(i))).collect()
    }

    #[test]
    fn no_row_without_ticker() {
        assert!(PairState::new(pair(), Interval::H1).row(UP, NOON, &Outside::default()).is_none());
    }

    #[test]
    fn dead_pairs_have_no_row() {
        let mut s = PairState::new(pair(), Interval::H1);
        let dead = Ticker { last: 0.0, quote_volume_24h: 0.0, ..ticker(1.0) };
        s.on_ticker(dead);
        assert!(s.row(UP, NOON, &Outside::default()).is_none(), "zero price");
        s.on_ticker(Ticker { last: 2.0, ..dead });
        assert!(s.row(UP, NOON, &Outside::default()).is_none(), "nothing traded in 24h");
        s.on_ticker(Ticker { last: 2.0, quote_volume_24h: 10.0, ..dead });
        assert_eq!(s.row(UP, NOON, &Outside::default()).map(|r| r.price_decimals), Some(Some(2)));
    }

    #[test]
    fn repeated_backfill_is_ignored() {
        let mut s = PairState::new(pair(), Interval::H1);
        let b: Vec<_> = (0..60).map(|i| candle(i, 100.0 + i as f64)).collect();
        s.on_backfill(Interval::H1, &b);
        s.on_backfill(Interval::H1, &b);
        assert_eq!(s.history.len(), 60);
    }

    #[test]
    fn indicators_appear_after_warmup() {
        let mut s = PairState::new(pair(), Interval::H1);
        s.on_ticker(ticker(160.0));
        assert_eq!(s.row(UP, NOON, &Outside::default()).and_then(|r| r.rsi14), None);
        let b: Vec<_> = (0..60).map(|i| candle(i, 100.0 + i as f64)).collect();
        s.on_backfill(Interval::H1, &b);
        s.on_candle(Interval::H1, candle(60, 160.0), false, 2);
        let row = s.row(UP, NOON, &Outside::default()).unwrap_or_else(|| panic!("row expected"));
        assert!(!row.stale);
        assert_eq!(row.change_24h_pct, 60.0);
        // Every bar closed higher, so RSI pins at 100.
        assert_eq!(row.rsi14, Some(100.0));
        assert!(row.ema20_dist_pct.is_some_and(|v| v > 0.0));
        assert_eq!(row.rel_volume, Some(1.0));
        assert!(
            s.row(&[], NOON, &Outside::default()).is_some_and(|r| r.stale),
            "feed down means stale"
        );
    }

    #[test]
    fn changes_reach_back_their_window() {
        let mut s = PairState::new(pair(), Interval::H1);
        s.on_ticker(ticker(110.0));
        // 1m closes count up from 100, one per bar. The bar that closed at
        // 11:00, an hour before noon, is index 9, so it closed at 109.
        s.on_backfill(Interval::M1, &bars(Interval::M1, 70, NOON, |i| 100.0 + i as f64));
        let row = s.row(UP, NOON, &Outside::default()).unwrap_or_else(|| panic!("row"));
        assert_eq!(row.change_1h_pct, Some((110.0 - 109.0) / 109.0 * 100.0));

        s.on_backfill(Interval::M15, &bars(Interval::M15, 20, NOON, |_| 100.0));
        s.on_backfill(Interval::D1, &bars(Interval::D1, 40, NOON - 12 * HOUR, |_| 55.0));
        s.on_backfill(Interval::H1, &bars(Interval::H1, 200, NOON, |_| 88.0));
        let row = s.row(UP, NOON, &Outside::default()).unwrap_or_else(|| panic!("row"));
        assert_eq!(row.change_4h_pct, Some(10.0));
        assert_eq!(row.change_7d_pct, Some((110.0 - 88.0) / 88.0 * 100.0));
        assert_eq!(row.change_30d_pct, Some(100.0));
    }

    #[test]
    fn the_hour_change_is_there_right_after_the_history_loads() {
        // What the feed loads at start: 62 closed 1-minute bars up to the
        // current minute. Twenty seconds into that minute the bar that
        // closed at 11:00 is already in.
        let mut s = PairState::new(pair(), Interval::H1);
        s.on_ticker(ticker(101.0));
        s.on_backfill(Interval::M1, &bars(Interval::M1, 62, NOON, |_| 100.0));
        let row = s.row(UP, NOON + 20_000, &Outside::default()).unwrap_or_else(|| panic!("row"));
        assert_eq!(row.change_1h_pct, Some(1.0));
    }

    #[test]
    fn no_change_without_enough_history_or_across_a_gap() {
        let mut s = PairState::new(pair(), Interval::H1);
        s.on_ticker(ticker(110.0));
        // Only 30 minutes of 1m bars: no 1-hour change yet.
        s.on_backfill(Interval::M1, &bars(Interval::M1, 30, NOON, |_| 100.0));
        assert_eq!(s.row(UP, NOON, &Outside::default()).and_then(|r| r.change_1h_pct), None);
        // 1h bars that stop two days ago: the newest one before the 7-day
        // mark is fine, but a 1-day lookback would land in the gap.
        let mut t = PairState::new(pair(), Interval::H1);
        t.on_ticker(ticker(110.0));
        t.on_backfill(Interval::H1, &bars(Interval::H1, 200, NOON - 2 * DAY, |_| 100.0));
        assert!(t.row(UP, NOON, &Outside::default()).and_then(|r| r.change_7d_pct).is_some());
        assert_eq!(close_before(t.history.iter(), Interval::H1, NOON, DAY), None);
    }

    #[test]
    fn rsi_on_other_timeframes_and_daily_emas() {
        let mut s = PairState::new(pair(), Interval::H1);
        s.on_ticker(ticker(500.0));
        s.on_backfill(Interval::M15, &bars(Interval::M15, 40, NOON, |i| 100.0 + i as f64));
        s.on_backfill(Interval::H4, &bars(Interval::H4, 40, NOON, |i| 100.0 - i as f64));
        s.on_backfill(
            Interval::D1,
            &bars(Interval::D1, 250, NOON - 12 * HOUR, |i| 100.0 + i as f64),
        );
        let row = s.row(UP, NOON, &Outside::default()).unwrap_or_else(|| panic!("row"));
        assert_eq!(row.rsi14_15m, Some(100.0), "rising closes and a higher live price");
        assert!(row.rsi14_4h.is_some_and(|v| v > 50.0), "falling closes, then a jump up");
        assert!(row.rsi14_1d.is_some());
        assert!(row.ema50_1d_dist_pct.is_some_and(|v| v > 0.0));
        assert!(row.ema200_1d_dist_pct.is_some_and(|v| v > 0.0));
        // Only 100 daily bars: the 200-day EMA is not ready.
        let mut t = PairState::new(pair(), Interval::H1);
        t.on_ticker(ticker(500.0));
        t.on_backfill(Interval::D1, &bars(Interval::D1, 100, NOON - 12 * HOUR, |_| 100.0));
        let row = t.row(UP, NOON, &Outside::default()).unwrap_or_else(|| panic!("row"));
        assert_eq!((row.ema50_1d_dist_pct.is_some(), row.ema200_1d_dist_pct), (true, None));
    }

    #[test]
    fn buy_share_needs_taker_volume() {
        let mut s = PairState::new(pair(), Interval::H1);
        s.on_ticker(ticker(100.0));
        let mut minutes = bars(Interval::M1, 61, NOON, |_| 100.0);
        assert_eq!(s.row(UP, NOON, &Outside::default()).and_then(|r| r.buy_share_1h), None);
        for (i, c) in minutes.iter_mut().enumerate() {
            c.taker_buy_volume = Some(if i % 2 == 0 { 7.0 } else { 3.0 });
        }
        s.on_backfill(Interval::M1, &minutes);
        let share =
            s.row(UP, NOON, &Outside::default()).and_then(|r| r.buy_share_1h).unwrap_or_default();
        assert!((share - 50.0).abs() < 1.0, "about half: {share}");
        // A bar without taker volume makes the share unknown.
        s.on_candle(Interval::M1, candle(NOON, 100.0), false, NOON);
        assert_eq!(
            s.row(UP, NOON + MIN / 2, &Outside::default()).and_then(|r| r.buy_share_1h),
            None
        );
    }
}
