/// Relative Strength Index with Wilder's smoothing.
///
/// The first average gain and loss are simple means over `period` changes
/// (so `period + 1` closes). After that each average is
/// `(prev * (period - 1) + current) / period`.
#[derive(Debug, Clone)]
pub struct Rsi {
    period: usize,
    prev_close: Option<f64>,
    changes: usize,
    avg_gain: f64,
    avg_loss: f64,
}

impl Rsi {
    /// # Panics
    /// If `period` is zero.
    pub fn new(period: usize) -> Self {
        assert!(period > 0, "period must be positive");
        Self { period, prev_close: None, changes: 0, avg_gain: 0.0, avg_loss: 0.0 }
    }

    pub fn push(&mut self, close: f64) -> Option<f64> {
        let prev = self.prev_close.replace(close)?;
        let (gain, loss) = split(close - prev);
        let n = self.period as f64;
        self.changes += 1;
        if self.changes <= self.period {
            // Still collecting the seed: accumulate, then turn into a mean.
            self.avg_gain += gain;
            self.avg_loss += loss;
            if self.changes == self.period {
                self.avg_gain /= n;
                self.avg_loss /= n;
            }
        } else {
            self.avg_gain = (self.avg_gain * (n - 1.0) + gain) / n;
            self.avg_loss = (self.avg_loss * (n - 1.0) + loss) / n;
        }
        self.value()
    }

    pub fn peek(&self, close: f64) -> Option<f64> {
        let prev = self.prev_close?;
        if self.changes < self.period {
            return None;
        }
        let (gain, loss) = split(close - prev);
        let n = self.period as f64;
        Some(to_rsi((self.avg_gain * (n - 1.0) + gain) / n, (self.avg_loss * (n - 1.0) + loss) / n))
    }

    pub fn value(&self) -> Option<f64> {
        (self.changes >= self.period).then(|| to_rsi(self.avg_gain, self.avg_loss))
    }
}

fn split(change: f64) -> (f64, f64) {
    if change >= 0.0 { (change, 0.0) } else { (0.0, -change) }
}

fn to_rsi(avg_gain: f64, avg_loss: f64) -> f64 {
    match (avg_gain == 0.0, avg_loss == 0.0) {
        (true, true) => 50.0,
        (_, true) => 100.0,
        _ => 100.0 - 100.0 / (1.0 + avg_gain / avg_loss),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indicators::{SAMPLE_CLOSES, assert_close};

    #[test]
    fn matches_wilder_reference() {
        let mut rsi = Rsi::new(14);
        let out: Vec<f64> = SAMPLE_CLOSES.iter().filter_map(|&c| rsi.push(c)).collect();
        let expected = [70.4641, 66.2496, 66.4809, 69.3469, 66.2947, 57.915];
        assert_eq!(out.len(), expected.len());
        for (a, e) in out.iter().zip(expected) {
            assert_close(*a, e);
        }
    }

    #[test]
    fn peek_previews_next_close() {
        let mut rsi = Rsi::new(14);
        SAMPLE_CLOSES.iter().for_each(|&c| {
            rsi.push(c);
        });
        assert_close(rsi.peek(46.5).unwrap_or_default(), 64.9828);
    }

    #[test]
    fn flat_series_is_neutral() {
        let mut rsi = Rsi::new(3);
        let out = [1.0; 5].iter().filter_map(|&c| rsi.push(c)).last();
        assert_eq!(out, Some(50.0));
    }
}
