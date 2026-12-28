//! Turns snapshots into the smallest message a client needs.

use std::collections::{HashMap, HashSet};

use screeners_core::{FieldSet, Row, RowPatch, Screen, ServerMessage};

use crate::Snapshot;

pub struct ScreenView {
    screen: Screen,
    fields: FieldSet,
    /// Row id -> version the client has: `updated_at` plus the stale flag,
    /// which can flip without any value changing.
    sent: HashMap<String, (i64, bool)>,
    order: Vec<String>,
    total: u32,
    last_seq: Option<u64>,
}

impl ScreenView {
    /// `screen` must already be validated.
    pub fn new(screen: Screen) -> Self {
        let fields = FieldSet::of(&screen.columns);
        Self { screen, fields, sent: HashMap::new(), order: Vec::new(), total: 0, last_seq: None }
    }

    /// Returns `None` when the client is already up to date.
    pub fn render(&mut self, snapshot: &Snapshot) -> Option<ServerMessage> {
        // Seq 0 is the placeholder from before the engine's first publish.
        if snapshot.seq == 0 || self.last_seq == Some(snapshot.seq) {
            return None;
        }
        let first = self.last_seq.is_none();
        let (source, before) = if self.screen.group_by_coin {
            (&snapshot.by_coin, &snapshot.prev_by_coin)
        } else {
            (&snapshot.rows, &snapshot.prev)
        };
        // Having seen the snapshot just before this one, the client holds
        // exactly its version of each row, so a patch can carry only changes.
        let prev = before.as_deref().filter(|_| self.last_seq == Some(snapshot.seq - 1));
        self.last_seq = Some(snapshot.seq);

        let (total, rows) = self.screen.apply(source);
        let total = u32::try_from(total).unwrap_or(u32::MAX);
        let order: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();

        if first {
            self.remember(&rows, order, total);
            let rows = rows.iter().map(|r| RowPatch::full(r, self.fields)).collect();
            return Some(ServerMessage::Snapshot { seq: snapshot.seq, total, rows });
        }

        let upserts: Vec<RowPatch> = rows
            .iter()
            .filter_map(|r| {
                let Some(&version) = self.sent.get(&r.id) else {
                    return Some(RowPatch::full(r, self.fields));
                };
                if version == (r.updated_at, r.stale) {
                    return None;
                }
                Some(match prev.and_then(|p| p.get(&r.id)) {
                    Some(before) => RowPatch::diff(before, r, self.fields),
                    None => RowPatch::full(r, self.fields),
                })
            })
            .collect();
        let current: HashSet<&str> = order.iter().map(String::as_str).collect();
        let removed: Vec<String> =
            self.sent.keys().filter(|id| !current.contains(id.as_str())).cloned().collect();
        let order_changed = order != self.order;

        if upserts.is_empty() && removed.is_empty() && !order_changed && total == self.total {
            return None;
        }
        let order_out = order_changed.then(|| order.clone());
        self.remember(&rows, order, total);
        Some(ServerMessage::Delta { seq: snapshot.seq, total, order: order_out, upserts, removed })
    }

    fn remember(&mut self, rows: &[&Row], order: Vec<String>, total: u32) {
        self.sent = rows.iter().map(|r| (r.id.clone(), (r.updated_at, r.stale))).collect();
        self.order = order;
        self.total = total;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screeners_core::{Exchange, Field, Sort, SortDir};

    fn row(id: &str, change: f64, updated_at: i64) -> Row {
        Row {
            id: id.into(),
            exchange: Exchange::Binance,
            base: id.into(),
            quote: "USDT".into(),
            price: 1.0,
            price_decimals: None,
            change_24h_pct: change,
            quote_volume_24h: 1.0,
            rsi14: None,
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
            updated_at,
        }
    }

    fn snap(seq: u64, rows: Vec<Row>) -> Snapshot {
        Snapshot { seq, rows: std::sync::Arc::new(rows.into()), ..Snapshot::default() }
    }

    /// Like `snap`, with the rows of the snapshot before it.
    fn snap_after(seq: u64, rows: Vec<Row>, prev: Vec<Row>) -> Snapshot {
        Snapshot { prev: Some(std::sync::Arc::new(prev.into())), ..snap(seq, rows) }
    }

    fn view() -> ScreenView {
        ScreenView::new(Screen {
            sort: Sort { field: Field::Change24hPct, dir: SortDir::Desc },
            limit: 2,
            ..Screen::default()
        })
    }

    #[test]
    fn first_render_is_a_snapshot() {
        let mut v = view();
        let msg = v.render(&snap(1, vec![row("a", 1.0, 1), row("b", 2.0, 1)]));
        assert!(matches!(msg, Some(ServerMessage::Snapshot { total: 2, .. })));
    }

    #[test]
    fn nothing_before_the_first_publish() {
        let mut v = view();
        assert_eq!(v.render(&snap(0, vec![])), None, "seq 0 is the startup placeholder");
        assert!(matches!(
            v.render(&snap(1, vec![row("a", 1.0, 1)])),
            Some(ServerMessage::Snapshot { .. })
        ));
    }

    #[test]
    fn same_seq_or_no_change_sends_nothing() {
        let mut v = view();
        let rows = vec![row("a", 1.0, 1), row("b", 2.0, 1)];
        v.render(&snap(1, rows.clone()));
        assert_eq!(v.render(&snap(1, rows.clone())), None);
        assert_eq!(v.render(&snap(2, rows)), None);
    }

    #[test]
    fn delta_carries_changes_removals_and_order() {
        let mut v = view();
        v.render(&snap(1, vec![row("a", 1.0, 1), row("b", 2.0, 1), row("c", 0.0, 1)]));
        // c jumps to the top and pushes a out of the top 2.
        let msg = v.render(&snap(2, vec![row("a", 1.0, 1), row("b", 2.0, 1), row("c", 9.0, 2)]));
        let Some(ServerMessage::Delta { order, upserts, removed, total, .. }) = msg else {
            panic!("expected delta, got {msg:?}");
        };
        assert_eq!(total, 3);
        assert_eq!(order, Some(vec!["c".to_string(), "b".to_string()]));
        assert_eq!(upserts.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["c"]);
        assert_eq!(removed, ["a"]);
    }

    #[test]
    fn stale_flip_is_sent_even_without_new_values() {
        let mut v = view();
        v.render(&snap(1, vec![row("a", 1.0, 1)]));
        let mut dropped = row("a", 1.0, 1);
        dropped.stale = true;
        let msg = v.render(&snap(2, vec![dropped]));
        let Some(ServerMessage::Delta { upserts, .. }) = msg else {
            panic!("expected delta, got {msg:?}");
        };
        assert!(upserts.first().is_some_and(|r| r.stale == Some(true)));
    }

    #[test]
    fn after_the_previous_snapshot_only_changes_go_out() {
        let mut v = view();
        let first = vec![row("a", 1.0, 1), row("b", 2.0, 1)];
        v.render(&snap(1, first.clone()));
        let mut moved = row("a", 1.0, 2);
        moved.price = 1.5;
        let msg = v.render(&snap_after(2, vec![moved, row("b", 2.0, 1)], first));
        let Some(ServerMessage::Delta { upserts, .. }) = msg else {
            panic!("expected delta, got {msg:?}");
        };
        let a = upserts.first().unwrap_or_else(|| panic!("a changed"));
        assert_eq!((a.price, a.change_24h_pct, a.base.as_deref()), (Some(1.5), None, None));
    }

    #[test]
    fn a_skipped_snapshot_means_full_rows() {
        let mut v = view();
        v.render(&snap(1, vec![row("a", 1.0, 1)]));
        // Seq 2 never reached this client, so seq 2's rows are not what it has.
        let msg = v.render(&snap_after(3, vec![row("a", 4.0, 3)], vec![row("a", 3.0, 2)]));
        let Some(ServerMessage::Delta { upserts, .. }) = msg else {
            panic!("expected delta, got {msg:?}");
        };
        assert_eq!(upserts.first().and_then(|r| r.base.clone()).as_deref(), Some("a"));
    }

    #[test]
    fn rows_carry_only_the_columns_asked_for() {
        let mut v = ScreenView::new(Screen {
            columns: vec![Field::Rsi14],
            sort: Sort { field: Field::Change24hPct, dir: SortDir::Desc },
            ..Screen::default()
        });
        let mut a = row("a", 1.0, 1);
        a.rsi14 = Some(40.0);
        a.atr14_pct = Some(2.0);
        let Some(ServerMessage::Snapshot { rows, .. }) = v.render(&snap(1, vec![a])) else {
            panic!("expected snapshot");
        };
        assert_eq!((rows[0].rsi14, rows[0].atr14_pct), (Some(Some(40.0)), None));
    }
}
