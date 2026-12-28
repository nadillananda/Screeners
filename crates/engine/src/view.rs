//! Turns snapshots into the smallest message a client needs.

use std::collections::{HashMap, HashSet};

use screeners_core::{Row, Screen, ServerMessage};

use crate::Snapshot;

pub struct ScreenView {
    screen: Screen,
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
        Self { screen, sent: HashMap::new(), order: Vec::new(), total: 0, last_seq: None }
    }

    /// Returns `None` when the client is already up to date.
    pub fn render(&mut self, snapshot: &Snapshot) -> Option<ServerMessage> {
        // Seq 0 is the placeholder from before the engine's first publish.
        if snapshot.seq == 0 || self.last_seq == Some(snapshot.seq) {
            return None;
        }
        let first = self.last_seq.is_none();
        self.last_seq = Some(snapshot.seq);

        let (total, rows) = self.screen.apply(&snapshot.rows);
        let total = u32::try_from(total).unwrap_or(u32::MAX);
        let order: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();

        if first {
            self.remember(&rows, order, total);
            return Some(ServerMessage::Snapshot {
                seq: snapshot.seq,
                total,
                rows: rows.into_iter().cloned().collect(),
            });
        }

        let upserts: Vec<Row> = rows
            .iter()
            .filter(|r| self.sent.get(&r.id) != Some(&(r.updated_at, r.stale)))
            .map(|r| (*r).clone())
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
            stale: false,
            updated_at,
        }
    }

    fn snap(seq: u64, rows: Vec<Row>) -> Snapshot {
        Snapshot { seq, rows, ..Snapshot::default() }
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
        assert!(upserts.first().is_some_and(|r| r.stale));
    }
}
