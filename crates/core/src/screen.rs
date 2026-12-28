//! Screens: a set of conditions, a sort and a row limit, applied to rows.

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::market::Exchange;

/// Hard caps that keep one client from making the server do unbounded work.
pub const MAX_CONDITIONS: usize = 20;
pub const MAX_LIMIT: u16 = 1000;
pub const MAX_QUOTES: usize = 10;
pub const MAX_IDS: usize = 300;
pub const MAX_ID_LEN: usize = 64;
pub const MAX_SEARCH_LEN: usize = 24;
/// More than there are fields, so a client can always ask for all of them.
pub const MAX_COLUMNS: usize = 64;

/// One line in the screener table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Row {
    pub id: String,
    pub exchange: Exchange,
    pub base: String,
    pub quote: String,
    pub price: f64,
    /// Decimal places of the pair's price step on its exchange, if known.
    pub price_decimals: Option<u8>,
    pub change_24h_pct: f64,
    pub quote_volume_24h: f64,
    pub rsi14: Option<f64>,
    pub ema20_dist_pct: Option<f64>,
    pub ema50_dist_pct: Option<f64>,
    pub atr14_pct: Option<f64>,
    pub rel_volume: Option<f64>,
    /// Price change over the last hour, from 1-minute bars.
    pub change_1h_pct: Option<f64>,
    /// Price change over the last 4 hours, from 15-minute bars.
    pub change_4h_pct: Option<f64>,
    /// Price change over the last 7 days, from 1-hour bars.
    pub change_7d_pct: Option<f64>,
    /// Price change over the last 30 days, from daily bars.
    pub change_30d_pct: Option<f64>,
    /// RSI 14 on 15-minute bars.
    pub rsi14_15m: Option<f64>,
    /// RSI 14 on 4-hour bars.
    pub rsi14_4h: Option<f64>,
    /// RSI 14 on daily bars.
    pub rsi14_1d: Option<f64>,
    /// Distance from the 50-day EMA, percent.
    pub ema50_1d_dist_pct: Option<f64>,
    /// Distance from the 200-day EMA, percent.
    pub ema200_1d_dist_pct: Option<f64>,
    /// Share of the last hour's volume where the buyer took the ask, percent.
    pub buy_share_1h: Option<f64>,
    /// Share of the last 24 hours' volume where the buyer took the ask, percent.
    pub buy_share_24h: Option<f64>,
    /// Market cap of the coin in US dollars (CoinGecko), when known.
    pub market_cap: Option<f64>,
    /// The coin's rank by market cap.
    pub market_cap_rank: Option<u32>,
    /// On a one-row-per-coin screen: how many pairs this row stands for.
    pub markets: Option<u16>,
    /// On a one-row-per-coin screen: the gap between the highest and lowest
    /// price among the coin's dollar pairs, percent of the lowest.
    pub price_gap_pct: Option<f64>,
    /// Funding rate as an 8h rate, percent, averaged over the futures exchanges.
    pub funding_8h_pct: Option<f64>,
    /// Open interest in US dollars, added up over the futures exchanges.
    pub open_interest_usd: Option<f64>,
    /// Change in open interest over 24 hours, percent.
    pub oi_change_24h_pct: Option<f64>,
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
            Field::Change1hPct => self.change_1h_pct,
            Field::Change4hPct => self.change_4h_pct,
            Field::Change7dPct => self.change_7d_pct,
            Field::Change30dPct => self.change_30d_pct,
            Field::Rsi14M15 => self.rsi14_15m,
            Field::Rsi14H4 => self.rsi14_4h,
            Field::Rsi14D1 => self.rsi14_1d,
            Field::Ema50D1DistPct => self.ema50_1d_dist_pct,
            Field::Ema200D1DistPct => self.ema200_1d_dist_pct,
            Field::BuyShare1h => self.buy_share_1h,
            Field::BuyShare24h => self.buy_share_24h,
            Field::MarketCap => self.market_cap,
            Field::MarketCapRank => self.market_cap_rank.map(f64::from),
            Field::PriceGapPct => self.price_gap_pct,
            Field::Funding8hPct => self.funding_8h_pct,
            Field::OpenInterestUsd => self.open_interest_usd,
            Field::OiChange24hPct => self.oi_change_24h_pct,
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
    #[serde(rename = "change_1h_pct")]
    Change1hPct,
    #[serde(rename = "change_4h_pct")]
    Change4hPct,
    #[serde(rename = "change_7d_pct")]
    Change7dPct,
    #[serde(rename = "change_30d_pct")]
    Change30dPct,
    #[serde(rename = "rsi14_15m")]
    Rsi14M15,
    #[serde(rename = "rsi14_4h")]
    Rsi14H4,
    #[serde(rename = "rsi14_1d")]
    Rsi14D1,
    #[serde(rename = "ema50_1d_dist_pct")]
    Ema50D1DistPct,
    #[serde(rename = "ema200_1d_dist_pct")]
    Ema200D1DistPct,
    #[serde(rename = "buy_share_1h")]
    BuyShare1h,
    #[serde(rename = "buy_share_24h")]
    BuyShare24h,
    MarketCap,
    MarketCapRank,
    PriceGapPct,
    #[serde(rename = "funding_8h_pct")]
    Funding8hPct,
    OpenInterestUsd,
    #[serde(rename = "oi_change_24h_pct")]
    OiChange24hPct,
}

impl Field {
    /// This field's bit in a [`crate::FieldSet`].
    pub fn bit(self) -> u64 {
        1 << (self as u32)
    }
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
    /// Leave out pairs whose base asset is a stablecoin, fiat money or a gold
    /// token (see [`STABLE_BASES`]).
    #[serde(default)]
    pub hide_stables: bool,
    /// One row per coin instead of one per pair (see [`crate::by_coin`]).
    #[serde(default)]
    pub group_by_coin: bool,
    /// Optional fields to send with each row, usually the columns on screen.
    /// Empty sends all of them. Identity, price, 24h change and 24h volume
    /// always go out.
    #[serde(default)]
    pub columns: Vec<Field>,
}

impl Default for Screen {
    /// Every pair, busiest first, 100 rows.
    fn default() -> Self {
        Self {
            conditions: Vec::new(),
            quotes: Vec::new(),
            ids: Vec::new(),
            exchanges: Vec::new(),
            search: None,
            sort: Sort { field: Field::QuoteVolume24h, dir: SortDir::Desc },
            limit: 100,
            hide_stables: false,
            group_by_coin: false,
            columns: Vec::new(),
        }
    }
}

/// Base assets that barely move against the dollar: USD stablecoins, other
/// fiat money and its stablecoins, and gold tokens. Pairs like USDC/USDT or
/// EUR/USDT crowd lists without telling anyone much.
pub const STABLE_BASES: &[&str] = &[
    // US dollar stablecoins
    "USDT", "USDC", "FDUSD", "TUSD", "USDP", "DAI", "BUSD", "PYUSD", "USDE", "USDS", "USD1",
    "RLUSD", "USDD", "GUSD", "BFUSD", "XUSD", "USDG", "USDQ",
    // Other fiat money and fiat stablecoins
    "EUR", "EURI", "EURC", "AEUR", "EURQ", "GBP", "TRY", "BRL", "JPY", "AUD", "PLN", "RON", "ARS",
    "MXN", "ZAR", "UAH", "COP", "CZK", "IDRT", "BIDR", // Gold
    "PAXG", "XAUT",
];

/// True when `base` is in [`STABLE_BASES`], ignoring case.
pub fn is_stable_base(base: &str) -> bool {
    STABLE_BASES.iter().any(|s| s.eq_ignore_ascii_case(base))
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
    #[error("a screen can list at most {MAX_COLUMNS} columns")]
    TooManyColumns,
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
        if self.columns.len() > MAX_COLUMNS {
            return Err(ScreenError::TooManyColumns);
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
    ///
    /// With search text, exact symbol matches come first, then symbols that
    /// start with the text, then the rest; the screen's sort applies within
    /// each group.
    pub fn apply<'a>(&self, rows: &'a [Row]) -> (usize, Vec<&'a Row>) {
        let matcher = self.matcher();
        let mut hits: Vec<&Row> = rows.iter().filter(|r| matcher.matches(r)).collect();
        let total = hits.len();
        let limit = usize::from(self.limit);
        let rank = |r: &Row| matcher.search.as_deref().map_or(0, |q| search_rank(&r.base, q));
        let cmp = |a: &&Row, b: &&Row| rank(a).cmp(&rank(b)).then_with(|| self.compare(a, b));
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
            && !(s.hide_stables && is_stable_base(&row.base))
            && (s.exchanges.is_empty() || s.exchanges.contains(&row.exchange))
            && (self.ids.is_empty() || self.ids.contains(row.id.as_str()))
            && self.search.as_deref().is_none_or(|q| {
                contains_ignore_case(&row.base, q) || contains_ignore_case(&row.quote, q)
            })
            && s.conditions.iter().all(|c| c.matches(row))
    }
}

/// 0 for an exact symbol match, 1 when the symbol starts with the text, 2
/// otherwise. `query` must already be lowercase ASCII.
fn search_rank(base: &str, query: &str) -> u8 {
    if base.eq_ignore_ascii_case(query) {
        0
    } else if base.len() >= query.len()
        && base.as_bytes()[..query.len()].eq_ignore_ascii_case(query.as_bytes())
    {
        1
    } else {
        2
    }
}

/// `needle` must already be lowercase ASCII.
fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    haystack.as_bytes().windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Built-in screens shown to first-time users.
pub fn presets() -> Vec<(&'static str, &'static str, Screen)> {
    let liquid = Condition { field: Field::QuoteVolume24h, rule: Rule::Gt { value: 1_000_000.0 } };
    let desc = |field| Sort { field, dir: SortDir::Desc };
    let asc = |field| Sort { field, dir: SortDir::Asc };
    vec![
        (
            "top-gainers",
            "Top gainers",
            Screen {
                conditions: vec![liquid],
                sort: desc(Field::Change24hPct),
                hide_stables: true,
                ..Screen::default()
            },
        ),
        (
            "top-losers",
            "Top losers",
            Screen {
                conditions: vec![liquid],
                sort: asc(Field::Change24hPct),
                hide_stables: true,
                ..Screen::default()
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
                sort: desc(Field::RelVolume),
                hide_stables: true,
                ..Screen::default()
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
                sort: asc(Field::Rsi14),
                hide_stables: true,
                ..Screen::default()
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
                sort: desc(Field::Rsi14),
                hide_stables: true,
                ..Screen::default()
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
            price_decimals: None,
            change_24h_pct: change,
            quote_volume_24h: 5_000_000.0,
            rsi14: rsi,
            ema20_dist_pct: None,
            ema50_dist_pct: None,
            atr14_pct: None,
            rel_volume: None,
            change_1h_pct: None,
            change_4h_pct: None,
            change_7d_pct: None,
            change_30d_pct: None,
            rsi14_15m: None,
            rsi14_4h: None,
            rsi14_1d: None,
            ema50_1d_dist_pct: None,
            ema200_1d_dist_pct: None,
            buy_share_1h: None,
            buy_share_24h: None,
            market_cap: None,
            market_cap_rank: None,
            markets: None,
            price_gap_pct: None,
            funding_8h_pct: None,
            open_interest_usd: None,
            oi_change_24h_pct: None,
            stale: false,
            updated_at: 0,
        }
    }

    fn screen(conditions: Vec<Condition>, field: Field, dir: SortDir, limit: u16) -> Screen {
        Screen { conditions, sort: Sort { field, dir }, limit, ..Screen::default() }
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
        assert_eq!(ids, ["ETH", "ETHFI"], "the exact symbol first, whatever the sort");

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
    fn search_ranks_exact_then_prefix_then_the_rest() {
        let rows = vec![
            row("BNSOL", 9.0, None),
            row("RESOLV", 8.0, None),
            row("SOLV", 7.0, None),
            row("SOL", 1.0, None),
        ];
        let mut s = screen(vec![], Field::Change24hPct, SortDir::Desc, 10);
        s.search = Some("sol".into());
        let ids: Vec<_> = s.apply(&rows).1.iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, ["SOL", "SOLV", "BNSOL", "RESOLV"]);
        // The limit keeps the best ranked rows.
        s.limit = 1;
        assert_eq!(s.apply(&rows).1[0].id, "SOL");
    }

    #[test]
    fn stablecoins_and_fiat_can_be_hidden() {
        let rows = vec![row("USDC", 0.0, None), row("EUR", 0.1, None), row("BTC", 1.0, None)];
        let mut s = screen(vec![], Field::Change24hPct, SortDir::Desc, 10);
        assert_eq!(s.apply(&rows).0, 3);
        s.hide_stables = true;
        let ids: Vec<_> = s.apply(&rows).1.iter().map(|r| r.id.clone()).collect();
        assert_eq!(ids, ["BTC"]);
        assert!(is_stable_base("usdc") && is_stable_base("PAXG") && !is_stable_base("BTC"));
        // Older saved screens have no such field and keep showing everything.
        let old: Screen =
            serde_json::from_str(r#"{"sort":{"field":"price","dir":"asc"},"limit":10}"#)
                .unwrap_or_default();
        assert!(!old.hide_stables);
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
