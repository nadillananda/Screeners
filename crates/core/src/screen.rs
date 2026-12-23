//! Screens: a set of conditions, a sort and a row limit, applied to rows.

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::market::Exchange;

/// Hard caps that keep one client from making the server do unbounded work.
pub const MAX_CONDITIONS: usize = 20;
pub const MAX_LIMIT: u16 = 500;
pub const MAX_QUOTES: usize = 10;
pub const MAX_IDS: usize = 300;
pub const MAX_ID_LEN: usize = 64;
pub const MAX_SEARCH_LEN: usize = 24;

/// One line in the screener table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Row {
    pub id: String,
    pub exchange: Exchange,
    pub base: String,
    pub quote: String,
    pub price: f64,
    pub change_24h_pct: f64,
    pub quote_volume_24h: f64,
    pub rsi14: Option<f64>,
    pub ema20_dist_pct: Option<f64>,
    pub ema50_dist_pct: Option<f64>,
    pub atr14_pct: Option<f64>,
    pub rel_volume: Option<f64>,
    /// True while this row's exchange feed is disconnected. The values are
    /// the last ones received before the drop.
    pub stale: bool,
    /// Last time any value in this row changed, Unix milliseconds.
    #[ts(type = "number")]
    pub updated_at: i64,
}

impl Row {
    pub fn get(&self, field: Field) -> Option<f64> {
        match field {
            Field::Price => Some(self.price),
            Field::Change24hPct => Some(self.change_24h_pct),
            Field::QuoteVolume24h => Some(self.quote_volume_24h),
            Field::Rsi14 => self.rsi14,
            Field::Ema20DistPct => self.ema20_dist_pct,
            Field::Ema50DistPct => self.ema50_dist_pct,
            Field::Atr14Pct => self.atr14_pct,
            Field::RelVolume => self.rel_volume,
        }
    }
}

/// A numeric column that can be filtered and sorted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Field {
    Price,
    #[serde(rename = "change_24h_pct")]
    Change24hPct,
    #[serde(rename = "quote_volume_24h")]
    QuoteVolume24h,
    Rsi14,
    Ema20DistPct,
    Ema50DistPct,
    Atr14Pct,
    RelVolume,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "snake_case")]
#[ts(export)]
pub enum Rule {
    Gt { value: f64 },
    Gte { value: f64 },
    Lt { value: f64 },
    Lte { value: f64 },
    Between { min: f64, max: f64 },
}

impl Rule {
    fn accepts(self, x: f64) -> bool {
        match self {
            Self::Gt { value } => x > value,
            Self::Gte { value } => x >= value,
            Self::Lt { value } => x < value,
            Self::Lte { value } => x <= value,
            Self::Between { min, max } => (min..=max).contains(&x),
        }
    }

    fn is_finite(self) -> bool {
        match self {
            Self::Gt { value } | Self::Gte { value } | Self::Lt { value } | Self::Lte { value } => {
                value.is_finite()
            }
            Self::Between { min, max } => min.is_finite() && max.is_finite() && min <= max,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Condition {
    pub field: Field,
    pub rule: Rule,
}

impl Condition {
    /// A row with no value for the field (indicator still warming up) never
    /// matches.
    pub fn matches(&self, row: &Row) -> bool {
        row.get(self.field).is_some_and(|x| self.rule.accepts(x))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sort {
    pub field: Field,
    pub dir: SortDir,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Screen {
    #[serde(default)]
    pub conditions: Vec<Condition>,
    /// Quote assets to include, e.g. `["USDT"]`. Empty means all.
    #[serde(default)]
    pub quotes: Vec<String>,
    /// Only these row ids, e.g. a watchlist. Empty means no restriction.
    #[serde(default)]
    pub ids: Vec<String>,
    /// Only these exchanges. Empty means all.
    #[serde(default)]
    pub exchanges: Vec<Exchange>,
    /// Case-insensitive text matched against the base and quote asset.
    #[serde(default)]
    #[ts(optional)]
    pub search: Option<String>,
    pub sort: Sort,
    pub limit: u16,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ScreenError {
    #[error("a screen can have at most {MAX_CONDITIONS} conditions")]
    TooManyConditions,
    #[error("a screen can have at most {MAX_QUOTES} quote assets")]
    TooManyQuotes,
    #[error("limit must be between 1 and {MAX_LIMIT}")]
    BadLimit,
    #[error("condition {0} has a value that is not a finite number or an empty range")]
    BadValue(usize),
    #[error("a screen can list at most {MAX_IDS} ids of up to {MAX_ID_LEN} characters")]
    TooManyIds,
    #[error("search text can be at most {MAX_SEARCH_LEN} characters")]
    SearchTooLong,
}

impl Screen {
    pub fn validate(&self) -> Result<(), ScreenError> {
        if self.conditions.len() > MAX_CONDITIONS {
            return Err(ScreenError::TooManyConditions);
        }
        if self.quotes.len() > MAX_QUOTES {
            return Err(ScreenError::TooManyQuotes);
        }
        if self.limit == 0 || self.limit > MAX_LIMIT {
            return Err(ScreenError::BadLimit);
        }
        if let Some(i) = self.conditions.iter().position(|c| !c.rule.is_finite()) {
            return Err(ScreenError::BadValue(i));
        }
        if self.ids.len() > MAX_IDS || self.ids.iter().any(|id| id.len() > MAX_ID_LEN) {
            return Err(ScreenError::TooManyIds);
        }
        if self.search.as_ref().is_some_and(|s| s.chars().count() > MAX_SEARCH_LEN) {
            return Err(ScreenError::SearchTooLong);
        }
        Ok(())
    }

    pub fn matches(&self, row: &Row) -> bool {
        self.matcher().matches(row)
    }

    /// Prepares lookups once so filtering many rows stays cheap.
    fn matcher(&self) -> Matcher<'_> {
        Matcher {
            screen: self,
            ids: self.ids.iter().map(String::as_str).collect(),
            search: self
                .search
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_ascii_lowercase),
        }
    }

    /// Every row that passes the filters, in input order, ignoring sort and
    /// limit. Alerts use this so a coin counts as "in" the screen whether or
    /// not it would make the visible top N.
    pub fn filter<'a>(&'a self, rows: &'a [Row]) -> impl Iterator<Item = &'a Row> + 'a {
        let matcher = self.matcher();
        rows.iter().filter(move |r| matcher.matches(r))
    }

    /// Filter, sort and limit `rows`. Returns the number of matches before
    /// the limit and the rows to show, in order.
    ///
    /// Uses a partial selection first so the cost of sorting stays
    /// proportional to `limit`, not to the number of matches.
    pub fn apply<'a>(&self, rows: &'a [Row]) -> (usize, Vec<&'a Row>) {
        let matcher = self.matcher();
        let mut hits: Vec<&Row> = rows.iter().filter(|r| matcher.matches(r)).collect();
        let total = hits.len();
        let limit = usize::from(self.limit);
        let cmp = |a: &&Row, b: &&Row| self.compare(a, b);
        if hits.len() > limit {
            hits.select_nth_unstable_by(limit, cmp);
            hits.truncate(limit);
        }
        hits.sort_unstable_by(cmp);
        (total, hits)
    }

    /// Rows missing the sort value go last in both directions. Ties break on
    /// id so the order is stable between ticks.
    fn compare(&self, a: &Row, b: &Row) -> Ordering {
        let by_value = match (a.get(self.sort.field), b.get(self.sort.field)) {
            (Some(x), Some(y)) => match self.sort.dir {
                SortDir::Asc => x.total_cmp(&y),
                SortDir::Desc => y.total_cmp(&x),
            },
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        by_value.then_with(|| a.id.cmp(&b.id))
    }
}

struct Matcher<'a> {
    screen: &'a Screen,
    ids: HashSet<&'a str>,
    search: Option<String>,
}

impl Matcher<'_> {
    fn matches(&self, row: &Row) -> bool {
        let s = self.screen;
        (s.quotes.is_empty() || s.quotes.iter().any(|q| q == &row.quote))
            && (s.exchanges.is_empty() || s.exchanges.contains(&row.exchange))
            && (self.ids.is_empty() || self.ids.contains(row.id.as_str()))
            && self.search.as_deref().is_none_or(|q| {
                contains_ignore_case(&row.base, q) || contains_ignore_case(&row.quote, q)
            })
            && s.conditions.iter().all(|c| c.matches(row))
    }
}

/// `needle` must already be lowercase ASCII.
fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    haystack.as_bytes().windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Built-in screens shown to first-time users.
pub fn presets() -> Vec<(&'static str, &'static str, Screen)> {
    let usd = || vec!["USDT".to_string(), "USDC".to_string(), "USD".to_string()];
    let liquid = Condition { field: Field::QuoteVolume24h, rule: Rule::Gt { value: 1_000_000.0 } };
    let desc = |field| Sort { field, dir: SortDir::Desc };
    let asc = |field| Sort { field, dir: SortDir::Asc };
    vec![
        (
            "top-gainers",
            "Top gainers",
            Screen {
                conditions: vec![liquid],
                quotes: usd(),
                ids: vec![],
                exchanges: vec![],
                search: None,
                sort: desc(Field::Change24hPct),
                limit: 100,
            },
        ),
        (
            "top-losers",
            "Top losers",
            Screen {
                conditions: vec![liquid],
                quotes: usd(),
                ids: vec![],
                exchanges: vec![],
                search: None,
                sort: asc(Field::Change24hPct),
                limit: 100,
            },
        ),
        (
            "volume-spike",
            "Volume spike",
            Screen {
                conditions: vec![
                    liquid,
                    Condition { field: Field::RelVolume, rule: Rule::Gt { value: 3.0 } },
                ],
                quotes: usd(),
                ids: vec![],
                exchanges: vec![],
                search: None,
                sort: desc(Field::RelVolume),
                limit: 100,
            },
        ),
        (
            "oversold",
            "Oversold",
            Screen {
                conditions: vec![
                    liquid,
                    Condition { field: Field::Rsi14, rule: Rule::Lt { value: 30.0 } },
                ],
                quotes: usd(),
                ids: vec![],
                exchanges: vec![],
                search: None,
                sort: asc(Field::Rsi14),
                limit: 100,
            },
        ),
        (
            "overbought",
            "Overbought",
            Screen {
                conditions: vec![
                    liquid,
                    Condition { field: Field::Rsi14, rule: Rule::Gt { value: 70.0 } },
                ],
                quotes: usd(),
                ids: vec![],
                exchanges: vec![],
                search: None,
                sort: desc(Field::Rsi14),
                limit: 100,
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, change: f64, rsi: Option<f64>) -> Row {
        Row {
            id: id.into(),
            exchange: Exchange::Binance,
            base: id.into(),
            quote: "USDT".into(),
            price: 1.0,
            change_24h_pct: change,
            quote_volume_24h: 5_000_000.0,
            rsi14: rsi,
            ema20_dist_pct: None,
            ema50_dist_pct: None,
            atr14_pct: None,
            rel_volume: None,
            stale: false,
            updated_at: 0,
        }
    }

    fn screen(conditions: Vec<Condition>, field: Field, dir: SortDir, limit: u16) -> Screen {
        Screen {
            conditions,
            quotes: vec![],
            ids: vec![],
            exchanges: vec![],
            search: None,
            sort: Sort { field, dir },
            limit,
        }
    }

    #[test]
    fn filters_sorts_and_limits() {
        let rows = vec![
            row("a", 1.0, None),
            row("b", 5.0, None),
            row("c", -2.0, None),
            row("d", 3.0, None),
        ];
        let s = screen(
            vec![Condition { field: Field::Change24hPct, rule: Rule::Gt { value: 0.0 } }],
            Field::Change24hPct,
            SortDir::Desc,
            2,
        );
        let (total, out) = s.apply(&rows);
        assert_eq!(total, 3);
        assert_eq!(out.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["b", "d"]);
    }

    #[test]
    fn missing_values_never_match_and_sort_last() {
        let rows = vec![row("a", 0.0, None), row("b", 0.0, Some(20.0)), row("c", 0.0, Some(80.0))];
        let oversold = screen(
            vec![Condition { field: Field::Rsi14, rule: Rule::Lt { value: 30.0 } }],
            Field::Rsi14,
            SortDir::Asc,
            10,
        );
        assert_eq!(oversold.apply(&rows).0, 1);

        let all = screen(vec![], Field::Rsi14, SortDir::Desc, 10);
        let ids: Vec<_> = all.apply(&rows).1.iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, ["c", "b", "a"]);
    }

    #[test]
    fn rejects_unbounded_work() {
        let many = vec![
            Condition { field: Field::Price, rule: Rule::Gt { value: 0.0 } };
            MAX_CONDITIONS + 1
        ];
        assert_eq!(
            screen(many, Field::Price, SortDir::Asc, 10).validate(),
            Err(ScreenError::TooManyConditions)
        );
        assert_eq!(
            screen(vec![], Field::Price, SortDir::Asc, 0).validate(),
            Err(ScreenError::BadLimit)
        );
        let nan = vec![Condition { field: Field::Price, rule: Rule::Gt { value: f64::NAN } }];
        assert_eq!(
            screen(nan, Field::Price, SortDir::Asc, 10).validate(),
            Err(ScreenError::BadValue(0))
        );
    }

    #[test]
    fn ids_and_search_narrow_the_result() {
        let rows = vec![row("BTC", 1.0, None), row("ETH", 2.0, None), row("ETHFI", 3.0, None)];
        let mut s = screen(vec![], Field::Change24hPct, SortDir::Desc, 10);
        s.search = Some(" eth ".into());
        let ids: Vec<_> = s.apply(&rows).1.iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, ["ETHFI", "ETH"]);

        s.search = None;
        s.ids = vec!["BTC".into()];
        assert_eq!(s.apply(&rows).0, 1);

        s.ids.clear();
        s.exchanges = vec![Exchange::Kraken];
        assert_eq!(s.apply(&rows).0, 0, "every test row is on Binance");
        s.exchanges.clear();
        s.ids = vec!["x".repeat(MAX_ID_LEN + 1)];
        assert_eq!(s.validate(), Err(ScreenError::TooManyIds));
        s.ids.clear();
        s.search = Some("y".repeat(MAX_SEARCH_LEN + 1));
        assert_eq!(s.validate(), Err(ScreenError::SearchTooLong));
    }

    #[test]
    fn presets_are_valid() {
        for (slug, _, s) in presets() {
            assert!(s.validate().is_ok(), "{slug}");
        }
    }

    #[test]
    fn json_shape_is_stable() {
        let c = Condition { field: Field::Rsi14, rule: Rule::Between { min: 30.0, max: 70.0 } };
        let json = serde_json::to_string(&c).unwrap_or_default();
        assert_eq!(json, r#"{"field":"rsi14","rule":{"op":"between","min":30.0,"max":70.0}}"#);
    }
}
