use crate::market::Candle;

/// Average True Range with Wilder's smoothing.
///
/// True range is the largest of: high - low, |high - previous close| and
/// |low - previous close|. The first bar has no previous close, so its true
/// range is high - low.
#[derive(Debug, Clone)]
pub struct Atr {
    period: usize,
    prev_close: Option<f64>,
    seen: usize,
    value: f64,
}

impl Atr {
    /// # Panics
    /// If `period` is zero.
    pub fn new(period: usize) -> Self {
        assert!(period > 0, "period must be positive");
        Self { period, prev_close: None, seen: 0, value: 0.0 }
    }

    pub fn push(&mut self, candle: &Candle) -> Option<f64> {
        let tr = match self.prev_close {
            Some(pc) => (candle.high - candle.low)
                .max((candle.high - pc).abs())
                .max((candle.low - pc).abs()),
            None => candle.high - candle.low,
        };
        self.prev_close = Some(candle.close);
        let n = self.period as f64;
        self.seen += 1;
        if self.seen <= self.period {
            self.value += tr;
            if self.seen == self.period {
                self.value /= n;
            }
        } else {
            self.value = (self.value * (n - 1.0) + tr) / n;
        }
        self.value()
    }

    pub fn value(&self) -> Option<f64> {
        (self.seen >= self.period).then_some(self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(high: f64, low: f64, close: f64) -> Candle {
        Candle { open_time: 0, open: close, high, low, close, volume: 0.0, taker_buy_volume: None }
    }

    #[test]
    fn uses_gaps_from_previous_close() {
        let mut atr = Atr::new(2);
        assert_eq!(atr.push(&bar(11.0, 9.0, 10.0)), None); // tr 2
        assert_eq!(atr.push(&bar(15.0, 14.0, 14.5)), Some(3.5)); // tr 5 (gap up)
        assert_eq!(atr.push(&bar(15.0, 13.5, 14.0)), Some(2.5)); // (3.5 + 1.5) / 2
    }
}
