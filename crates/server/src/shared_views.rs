//! Screen updates shared between clients (docs/perf.md).
//!
//! What a client is sent depends only on its screen, the snapshot it saw
//! last and the new snapshot: after a render, a `ScreenView` holds exactly
//! the rows of the snapshot it rendered. So clients on the same screen that
//! are at the same snapshot get the same bytes, and those bytes are worked
//! out and encoded once. Thousands of visitors on the default screen then
//! cost about as much as one.
//!
//! Each distinct screen gets a [`Feed`] that keeps the last few snapshots
//! and caches each update by (from, to) snapshot. A client that fell
//! further behind than that gets a full snapshot, which it applies the
//! same way as on connect.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use axum::body::Bytes;
use screeners_core::{Screen, ServerMessage};
use screeners_engine::{ScreenView, Snapshot};

/// Snapshots a feed keeps, so a client a few behind still gets a delta.
const KEEP_SNAPSHOTS: usize = 8;

/// One update, ready to send.
#[derive(Clone)]
pub struct Rendered {
    pub msg: Arc<ServerMessage>,
    /// MessagePack, encoded once for everyone.
    pub bin: Bytes,
}

#[derive(Default)]
pub struct SharedViews {
    feeds: Mutex<HashMap<String, Weak<Feed>>>,
}

impl SharedViews {
    /// The feed for `screen`, shared with every client on the same screen.
    /// `screen` must already be validated.
    pub fn feed(&self, screen: Screen) -> Arc<Feed> {
        let key = serde_json::to_string(&screen).unwrap_or_default();
        let mut feeds = self.feeds.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(feed) = feeds.get(&key).and_then(Weak::upgrade) {
            return feed;
        }
        // Clients drop their feed when they leave or change screens.
        feeds.retain(|_, f| f.strong_count() > 0);
        let feed = Arc::new(Feed { screen, inner: Mutex::default() });
        feeds.insert(key, Arc::downgrade(&feed));
        feed
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.feeds.lock().unwrap_or_else(PoisonError::into_inner).len()
    }
}

pub struct Feed {
    screen: Screen,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    /// Oldest first.
    recent: VecDeque<Arc<Snapshot>>,
    cache: HashMap<(Option<u64>, u64), Option<Rendered>>,
}

impl Feed {
    /// The update for a client that last saw snapshot `from` (`None` for a
    /// new client). `None` means the client is already up to date.
    pub fn render(&self, from: Option<u64>, snap: &Arc<Snapshot>) -> Option<Rendered> {
        if snap.seq == 0 || from == Some(snap.seq) {
            return None;
        }
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.remember(snap);
        let base = from.and_then(|f| inner.recent.iter().find(|s| s.seq == f).cloned());
        let key = (base.as_ref().map(|s| s.seq), snap.seq);
        if let Some(hit) = inner.cache.get(&key) {
            return hit.clone();
        }
        let mut view = ScreenView::new(self.screen.clone());
        if let Some(base) = &base {
            let _ = view.render(base);
        }
        let out = view.render(snap).and_then(|msg| {
            let bin = rmp_serde::to_vec_named(&msg)
                .map_err(|err| tracing::error!(%err, "failed to encode message"))
                .ok()?;
            Some(Rendered { msg: Arc::new(msg), bin: bin.into() })
        });
        inner.cache.insert(key, out.clone());
        out
    }
}

impl Inner {
    fn remember(&mut self, snap: &Arc<Snapshot>) {
        if self.recent.iter().any(|s| s.seq == snap.seq) {
            return;
        }
        self.recent.push_back(Arc::clone(snap));
        self.recent.make_contiguous().sort_by_key(|s| s.seq);
        while self.recent.len() > KEEP_SNAPSHOTS {
            self.recent.pop_front();
        }
        let oldest = self.recent.front().map_or(0, |s| s.seq);
        self.cache.retain(|(_, to), _| *to >= oldest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screeners_core::{Exchange, Row};
    use screeners_engine::Rows;

    fn row(id: &str, price: f64, updated_at: i64) -> Row {
        let mut r: Row = serde_json::from_value(serde_json::json!({
            "id": id, "exchange": "binance", "base": id, "quote": "USDT", "price": price,
            "change_24h_pct": 1.0, "quote_volume_24h": 5.0e6, "stale": false, "updated_at": updated_at
        }))
        .unwrap_or_else(|e| panic!("{e}"));
        r.exchange = Exchange::Binance;
        r
    }

    fn snap(seq: u64, prev: Option<&Arc<Snapshot>>, rows: Vec<Row>) -> Arc<Snapshot> {
        Arc::new(Snapshot {
            seq,
            rows: Arc::new(Rows::new(rows)),
            prev: prev.map(|p| Arc::clone(&p.rows)),
            ..Snapshot::default()
        })
    }

    #[test]
    fn same_screen_shares_one_feed_and_matches_a_private_view() {
        let views = SharedViews::default();
        let a = views.feed(Screen::default());
        let b = views.feed(Screen::default());
        assert!(Arc::ptr_eq(&a, &b));
        let other = views.feed(Screen { limit: 5, ..Screen::default() });
        assert!(!Arc::ptr_eq(&a, &other));
        drop(other);
        let _c = views.feed(Screen { limit: 6, ..Screen::default() });
        assert_eq!(views.len(), 2, "the dropped feed is cleared");

        let s1 = snap(1, None, vec![row("x", 1.0, 10), row("y", 2.0, 10)]);
        let s2 = snap(2, Some(&s1), vec![row("x", 1.5, 11), row("y", 2.0, 10)]);
        let s3 = snap(3, Some(&s2), vec![row("x", 1.6, 12), row("y", 2.1, 12)]);

        // A private view that saw every snapshot, as before.
        let mut private = ScreenView::new(Screen::default());
        let p1 = private.render(&s1);
        let p2 = private.render(&s2);
        let p3 = private.render(&s3);

        let f1 = a.render(None, &s1).map(|r| (*r.msg).clone());
        let f2 = a.render(Some(1), &s2);
        let f2_again = b.render(Some(1), &s2);
        assert_eq!(f1, p1);
        assert_eq!(f2.as_ref().map(|r| (*r.msg).clone()), p2);
        assert!(
            matches!((&f2, &f2_again), (Some(x), Some(y)) if Arc::ptr_eq(&x.msg, &y.msg)),
            "the second client gets the cached bytes"
        );
        assert_eq!(a.render(Some(2), &s3).map(|r| (*r.msg).clone()), p3);
        assert!(a.render(Some(3), &s3).is_none(), "already up to date");
    }

    #[test]
    fn a_client_that_fell_far_behind_gets_a_full_snapshot() {
        let views = SharedViews::default();
        let feed = views.feed(Screen::default());
        let mut prev: Option<Arc<Snapshot>> = None;
        let mut last = None;
        for seq in 1..=12 {
            let s = snap(seq, prev.as_ref(), vec![row("x", seq as f64, seq as i64)]);
            let _ = feed.render(Some(seq.saturating_sub(1)).filter(|v| *v > 0), &s);
            prev = Some(Arc::clone(&s));
            last = Some(s);
        }
        let last = last.unwrap_or_else(|| panic!("no snapshot"));
        let near = feed.render(Some(10), &last).map(|r| (*r.msg).clone());
        assert!(matches!(near, Some(ServerMessage::Delta { .. })));
        let far = feed.render(Some(2), &last).map(|r| (*r.msg).clone());
        assert!(matches!(far, Some(ServerMessage::Snapshot { seq: 12, .. })));
        let cached = feed.inner.lock().unwrap_or_else(PoisonError::into_inner).cache.len();
        assert!(cached <= KEEP_SNAPSHOTS * 2, "old updates are dropped ({cached})");
    }
}
