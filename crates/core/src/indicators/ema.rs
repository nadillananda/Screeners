/// Exponential moving average, seeded with the simple average of the first
/// `period` values. Smoothing factor is `2 / (period + 1)`.
#[derive(Debug, Clone)]
pub struct Ema {
    period: usize,
    k: f64,
    seed_sum: f64,
    seen: usize,
    value: Option<f64>,
}

impl Ema {
    /// # Panics
    /// If `period` is zero.
    pub fn new(period: usize) -> Self {
        assert!(period > 0, "period must be positive");
        Self { period, k: 2.0 / (period as f64 + 1.0), seed_sum: 0.0, seen: 0, value: None }
    }

    pub fn push(&mut self, value: f64) -> Option<f64> {
        match self.value {
            Some(prev) => self.value = Some(prev + (value - prev) * self.k),
            None => {
                self.seed_sum += value;
                self.seen += 1;
                if self.seen == self.period {
                    self.value = Some(self.seed_sum / self.period as f64);
                }
            }
        }
        self.value
    }

    pub fn peek(&self, value: f64) -> Option<f64> {
        self.value.map(|prev| prev + (value - prev) * self.k)
    }

    pub fn value(&self) -> Option<f64> {
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indicators::{SAMPLE_CLOSES, assert_close};

    #[test]
    fn matches_reference_values() {
        let mut ema = Ema::new(10);
        let out: Vec<f64> = SAMPLE_CLOSES.iter().filter_map(|&c| ema.push(c)).collect();
        assert_eq!(out.len(), 11);
        assert_close(out[0], 44.779);
        assert_close(out[5], 45.5914);
        assert_close(out[10], 45.8704);
    }

    #[test]
    fn peek_does_not_change_state() {
        let mut ema = Ema::new(3);
        for c in [1.0, 2.0, 3.0] {
            ema.push(c);
        }
        let before = ema.value();
        let peeked = ema.peek(10.0);
        assert_eq!(ema.value(), before);
        assert_eq!(peeked, ema.push(10.0));
    }
}
