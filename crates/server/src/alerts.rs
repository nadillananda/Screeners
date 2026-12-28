//! The alert engine: watches every active alert's screen and reports coins
//! that enter or leave it.
//!
//! - Every `CHECK_EVERY` the latest snapshot is filtered once per alert. A
//!   coin is "in" when it passes the filters; sort and limit do not matter.
//! - Nothing is checked until the feeds have been up for `WARMUP`, so
//!   indicators filling in after a restart do not look like coins entering.
//! - The first check of an alert only records a baseline, so turning one on
//!   does not fire for every coin already in the screen.
//! - A coin that re-enters within `COOLDOWN` is not reported again, which
//!   keeps a coin hovering at a filter's edge from flooding the user.
//! - An alert set to fire once pauses itself after the first check that
//!   finds something; one past its end date pauses without firing.
//! - Events are stored, sent to the user's open tabs, sent with Web Push to
//!   the user's devices (unless the alert turns that off), and posted to the
//!   alert's webhook if it has one. Push and webhooks run in their own tasks
//!   so a slow endpoint never holds up the checks.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use screeners_core::{AlertEvent, AlertKind};
use screeners_engine::Snapshot;
use screeners_feeds::ErrorChain;
use screeners_store::{Alert, MAX_WEBHOOK_FAILURES, NewAlertEvent, Store};
use tokio::sync::{Notify, Semaphore, broadcast, watch};
use tokio::time::Instant;
use uuid::Uuid;

use crate::push::{Push, alert_notification};
use crate::webhooks;

const CHECK_EVERY: Duration = Duration::from_secs(5);
const WARMUP: Duration = Duration::from_secs(120);
const COOLDOWN: Duration = Duration::from_secs(15 * 60);
/// Most events one alert may produce per check.
const MAX_EVENTS_PER_CHECK: usize = 20;
/// Webhook requests in flight at once.
const WEBHOOK_SLOTS: usize = 16;
/// Alert history kept in the database.
const KEEP_DAYS: i32 = 30;

/// An alert event addressed to one user.
#[derive(Debug, Clone)]
pub struct UserEvent {
    pub user_id: Uuid,
    pub event: AlertEvent,
}

pub struct Alerts {
    pub events: broadcast::Sender<UserEvent>,
    reload: Notify,
    /// `PUBLIC_URL` origin, for links in webhook payloads.
    site: String,
    push: Arc<Push>,
}

impl Alerts {
    pub fn spawn(
        store: Store,
        snapshots: watch::Receiver<Arc<Snapshot>>,
        site: String,
        push: Arc<Push>,
    ) -> Arc<Self> {
        let (events, _) = broadcast::channel(1024);
        let alerts = Arc::new(Self { events, reload: Notify::new(), site, push });
        tokio::spawn(run(Arc::clone(&alerts), store, snapshots));
        alerts
    }

    /// Call after any alert changes so the engine picks it up right away.
    pub fn reload(&self) {
        self.reload.notify_one();
    }
}

struct Tracked {
    alert: Alert,
    /// Coins in the screen at the last check; `None` until the baseline.
    last: Option<HashSet<String>>,
    /// When each (coin, kind) last fired.
    fired: HashMap<(String, AlertKind), Instant>,
}

impl Tracked {
    fn new(alert: Alert) -> Self {
        Self { alert, last: None, fired: HashMap::new() }
    }
}

async fn run(alerts: Arc<Alerts>, store: Store, snapshots: watch::Receiver<Arc<Snapshot>>) {
    let slots = Arc::new(Semaphore::new(WEBHOOK_SLOTS));
    let mut tracked: Vec<Tracked> = Vec::new();
    let mut tick = tokio::time::interval(CHECK_EVERY);
    let mut prune = tokio::time::interval(Duration::from_secs(3600));
    let mut need_load = true;
    let mut feeds_up_since: Option<Instant> = None;
    loop {
        if need_load {
            need_load = false;
            match store.active_alerts().await {
                Ok(list) => tracked = reconcile(tracked, list),
                Err(err) => tracing::warn!(err = %ErrorChain(&err), "loading alerts failed"),
            }
        }
        tokio::select! {
            () = alerts.reload.notified() => need_load = true,
            _ = prune.tick() => {
                if let Err(err) = store.prune_alert_events(KEEP_DAYS).await {
                    tracing::warn!(err = %ErrorChain(&err), "pruning alert events failed");
                }
            }
            _ = tick.tick() => {
                let snap = snapshots.borrow().clone();
                let now = Instant::now();
                if snap.connected.is_empty() {
                    // Feeds down: hold the baselines, check again later.
                    feeds_up_since = None;
                    continue;
                }
                let since = *feeds_up_since.get_or_insert(now);
                if now.duration_since(since) < WARMUP {
                    continue;
                }
                let wall = time::OffsetDateTime::now_utc();
                let events = check(&mut tracked, &snap, now, wall);
                let (fired, ended) = finished(&tracked, &events, wall);
                if !events.is_empty() {
                    deliver(&alerts, &store, &slots, &tracked, events).await;
                }
                for (ids, reason) in [(fired, "fired"), (ended, "ended")] {
                    if ids.is_empty() {
                        continue;
                    }
                    if let Err(err) = store.pause_alerts(&ids, reason).await {
                        tracing::warn!(err = %ErrorChain(&err), "pausing alerts failed");
                        continue;
                    }
                    tracked.retain(|t| !ids.contains(&t.alert.id));
                }
            }
        }
    }
}

/// Keeps the baseline of alerts that still exist after a reload.
fn reconcile(old: Vec<Tracked>, fresh: Vec<Alert>) -> Vec<Tracked> {
    let mut old: HashMap<Uuid, Tracked> = old.into_iter().map(|t| (t.alert.id, t)).collect();
    fresh
        .into_iter()
        .map(|alert| match old.remove(&alert.id) {
            // Same screen: keep what we knew. Changed screen: start over.
            Some(prev) if prev.alert.screen == alert.screen => Tracked { alert, ..prev },
            _ => Tracked::new(alert),
        })
        .collect()
}

/// Alerts to pause after a check: once alerts that fired, and alerts past
/// their end date.
fn finished(
    tracked: &[Tracked],
    events: &[(usize, AlertEvent)],
    wall: time::OffsetDateTime,
) -> (Vec<Uuid>, Vec<Uuid>) {
    let fired_now: HashSet<usize> = events.iter().map(|(i, _)| *i).collect();
    let mut fired = Vec::new();
    let mut ended = Vec::new();
    for (i, t) in tracked.iter().enumerate() {
        if t.alert.once && fired_now.contains(&i) {
            fired.push(t.alert.id);
        } else if t.alert.ends_at.is_some_and(|e| e <= wall) {
            ended.push(t.alert.id);
        }
    }
    (fired, ended)
}

/// Checks every alert once. Returns (alert index, event) pairs.
fn check(
    tracked: &mut [Tracked],
    snap: &Snapshot,
    now: Instant,
    wall: time::OffsetDateTime,
) -> Vec<(usize, AlertEvent)> {
    if snap.rows.is_empty() {
        return Vec::new();
    }
    let at = wall.unix_timestamp() * 1000;
    let prices: HashMap<&str, f64> = snap.rows.iter().map(|r| (r.id.as_str(), r.price)).collect();
    let mut out = Vec::new();
    for (i, t) in tracked.iter_mut().enumerate() {
        if t.alert.ends_at.is_some_and(|e| e <= wall) {
            continue;
        }
        let rows = if t.alert.screen.group_by_coin { &snap.by_coin } else { &snap.rows };
        let current: HashSet<String> = t.alert.screen.filter(rows).map(|r| r.id.clone()).collect();
        let Some(last) = t.last.replace(current.clone()) else { continue };
        let mut changes: Vec<(String, AlertKind)> = Vec::new();
        if t.alert.on_enter {
            changes.extend(current.difference(&last).map(|id| (id.clone(), AlertKind::Enter)));
        }
        if t.alert.on_leave {
            changes.extend(last.difference(&current).map(|id| (id.clone(), AlertKind::Leave)));
        }
        changes.sort();
        t.fired.retain(|_, when| now.duration_since(*when) < COOLDOWN);
        for (pair_id, kind) in changes.into_iter().take(MAX_EVENTS_PER_CHECK) {
            let key = (pair_id.clone(), kind);
            if t.fired.contains_key(&key) {
                continue;
            }
            t.fired.insert(key, now);
            out.push((
                i,
                AlertEvent {
                    alert_id: t.alert.id.to_string(),
                    screen_name: t.alert.screen_name.clone(),
                    price: prices.get(pair_id.as_str()).copied().unwrap_or(0.0),
                    pair_id,
                    kind,
                    at,
                },
            ));
        }
    }
    out
}

async fn deliver(
    alerts: &Arc<Alerts>,
    store: &Store,
    slots: &Arc<Semaphore>,
    tracked: &[Tracked],
    events: Vec<(usize, AlertEvent)>,
) {
    let rows: Vec<NewAlertEvent> = events
        .iter()
        .map(|(i, e)| NewAlertEvent {
            alert_id: tracked[*i].alert.id,
            user_id: tracked[*i].alert.user_id,
            pair_id: e.pair_id.clone(),
            kind: e.kind.as_str(),
            price: e.price,
        })
        .collect();
    if let Err(err) = store.insert_alert_events(&rows).await {
        tracing::warn!(err = %ErrorChain(&err), "storing alert events failed");
    }
    let mut hooks: HashMap<usize, Vec<AlertEvent>> = HashMap::new();
    let mut pushes: HashMap<usize, Vec<AlertEvent>> = HashMap::new();
    for (i, event) in events {
        let alert = &tracked[i].alert;
        // Nobody listening is fine; the event is stored.
        let _ = alerts.events.send(UserEvent { user_id: alert.user_id, event: event.clone() });
        if alert.push {
            pushes.entry(i).or_default().push(event.clone());
        }
        if alert.webhook_url.is_some() && !alert.webhook_paused() {
            hooks.entry(i).or_default().push(event);
        }
    }
    for (i, batch) in pushes {
        let alert = &tracked[i].alert;
        let Some(note) = alert_notification(&alert.screen_name, &alert.screen_slug, &batch) else {
            continue;
        };
        let (user_id, store, push) = (alert.user_id, store.clone(), Arc::clone(&alerts.push));
        tokio::spawn(async move {
            push.send_to_user(&store, user_id, &note).await;
        });
    }
    for (i, batch) in hooks {
        let alert = &tracked[i].alert;
        let (Some(url), Some(secret)) = (alert.webhook_url.clone(), alert.webhook_secret.clone())
        else {
            continue;
        };
        let Ok(slot) = Arc::clone(slots).try_acquire_owned() else {
            tracing::warn!(alert = %alert.id, "webhook skipped: too many in flight");
            continue;
        };
        let body = webhook_body(&alerts.site, alert, &batch);
        let (id, store, alerts) = (alert.id, store.clone(), Arc::clone(alerts));
        tokio::spawn(async move {
            let result = webhooks::deliver(&url, &secret, &body).await;
            drop(slot);
            let error = result.err();
            if let Some(err) = &error {
                tracing::info!(alert = %id, %err, "webhook failed");
            }
            match store.record_webhook(id, error.as_deref()).await {
                // Reload so the engine sees the pause and stops sending.
                Ok(failures) if failures >= MAX_WEBHOOK_FAILURES => alerts.reload(),
                Ok(_) => {}
                Err(err) => tracing::warn!(err = %ErrorChain(&err), "recording webhook failed"),
            }
        });
    }
}

/// What a webhook receives: the screen, its link, and each event with a
/// link to the coin's chart.
fn webhook_body(site: &str, alert: &Alert, events: &[AlertEvent]) -> serde_json::Value {
    let events: Vec<serde_json::Value> = events
        .iter()
        .map(|e| {
            let mut v = serde_json::to_value(e).unwrap_or_default();
            if let Some(obj) = v.as_object_mut() {
                obj.insert("chart_url".into(), format!("{site}/?chart={}", e.pair_id).into());
            }
            v
        })
        .collect();
    serde_json::json!({
        "screen": alert.screen_name,
        "screen_url": format!("{site}/?s={}", alert.screen_slug),
        "events": events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use screeners_core::{Condition, Exchange, Field, Row, Rule, Screen, Sort, SortDir};

    fn row(id: &str, change: f64) -> Row {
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
            updated_at: 0,
        }
    }

    fn tracked(on_leave: bool, limit: u16) -> Tracked {
        let screen = Screen {
            conditions: vec![Condition {
                field: Field::Change24hPct,
                rule: Rule::Gt { value: 5.0 },
            }],
            sort: Sort { field: Field::Change24hPct, dir: SortDir::Desc },
            limit,
            ..Screen::default()
        };
        Tracked::new(Alert {
            id: Uuid::nil(),
            user_id: Uuid::nil(),
            screen_id: Uuid::nil(),
            screen_slug: "abcdefgh".into(),
            screen_name: "Movers".into(),
            screen,
            on_enter: true,
            on_leave,
            active: true,
            push: true,
            webhook_url: None,
            webhook_secret: None,
            webhook_failures: 0,
            webhook_error: None,
            once: false,
            ends_at: None,
            paused_reason: None,
            created_at: time::OffsetDateTime::UNIX_EPOCH,
        })
    }

    fn check_now(t: &mut [Tracked], snap: &Snapshot, now: Instant) -> Vec<(usize, AlertEvent)> {
        check(t, snap, now, time::OffsetDateTime::now_utc())
    }

    #[test]
    fn once_alerts_pause_after_firing_and_ended_ones_stop() {
        let now = Instant::now();
        let wall = time::OffsetDateTime::now_utc();
        let mut t = vec![tracked(false, 10), tracked(false, 10)];
        t[0].alert.id = Uuid::from_u128(1);
        t[0].alert.once = true;
        t[1].alert.id = Uuid::from_u128(2);
        t[1].alert.ends_at = Some(wall - time::Duration::minutes(1));
        check(&mut t, &snap(vec![row("a", 1.0)]), now, wall);
        let events = check(&mut t, &snap(vec![row("a", 9.0)]), now, wall);
        assert_eq!(
            events.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            vec![0],
            "the ended one is quiet"
        );
        let (fired, ended) = finished(&t, &events, wall);
        assert_eq!((fired, ended), (vec![Uuid::from_u128(1)], vec![Uuid::from_u128(2)]));
        // A once alert that found nothing keeps going.
        assert_eq!(finished(&t, &[], wall).0, Vec::<Uuid>::new());
    }

    fn snap(rows: Vec<Row>) -> Snapshot {
        Snapshot { seq: 1, rows: Arc::new(rows.into()), ..Snapshot::default() }
    }

    #[test]
    fn first_check_is_a_baseline_then_entries_fire() {
        let mut t = vec![tracked(false, 100)];
        let now = Instant::now();
        assert!(check_now(&mut t, &snap(vec![row("a", 9.0), row("b", 1.0)]), now).is_empty());
        let events = check_now(&mut t, &snap(vec![row("a", 9.0), row("b", 7.0)]), now);
        assert_eq!(events.len(), 1);
        assert_eq!((events[0].1.pair_id.as_str(), events[0].1.kind), ("b", AlertKind::Enter));
    }

    #[test]
    fn leaving_fires_only_when_asked_and_cooldown_holds() {
        let mut t = vec![tracked(true, 100)];
        let now = Instant::now();
        check_now(&mut t, &snap(vec![row("a", 9.0)]), now);
        let left = check_now(&mut t, &snap(vec![row("a", 1.0)]), now);
        assert_eq!(left[0].1.kind, AlertKind::Leave);
        let back = check_now(&mut t, &snap(vec![row("a", 9.0)]), now);
        assert_eq!(back[0].1.kind, AlertKind::Enter);
        check_now(&mut t, &snap(vec![row("a", 1.0)]), now);
        // Same coin enters again within the cooldown: no second event.
        assert!(
            check_now(&mut t, &snap(vec![row("a", 9.0)]), now + Duration::from_secs(60)).is_empty()
        );
        check_now(&mut t, &snap(vec![row("a", 1.0)]), now + COOLDOWN * 2);
        assert_eq!(check_now(&mut t, &snap(vec![row("a", 9.0)]), now + COOLDOWN * 2).len(), 1);
    }

    #[test]
    fn the_visible_limit_does_not_matter() {
        // Limit 1, and "a" ranks above "b": "b" is still in the screen.
        let mut t = vec![tracked(false, 1)];
        let now = Instant::now();
        check_now(&mut t, &snap(vec![row("a", 20.0), row("b", 1.0)]), now);
        let events = check_now(&mut t, &snap(vec![row("a", 20.0), row("b", 7.0)]), now);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1.pair_id, "b");
    }

    #[test]
    fn webhook_bodies_link_back_to_the_app() {
        let t = tracked(false, 100);
        let event = AlertEvent {
            alert_id: t.alert.id.to_string(),
            screen_name: "Movers".into(),
            pair_id: "binance:BTC-USDT".into(),
            kind: AlertKind::Enter,
            price: 1.0,
            at: 0,
        };
        let body = webhook_body("https://s.example", &t.alert, &[event]);
        assert_eq!(body["screen_url"], "https://s.example/?s=abcdefgh");
        assert_eq!(body["events"][0]["chart_url"], "https://s.example/?chart=binance:BTC-USDT");
        assert_eq!(body["events"][0]["pair_id"], "binance:BTC-USDT");
    }

    #[test]
    fn reload_keeps_the_baseline_for_unchanged_alerts() {
        let mut t = vec![tracked(false, 100)];
        check_now(&mut t, &snap(vec![row("a", 9.0)]), Instant::now());
        let fresh = vec![t[0].alert.clone()];
        let kept = reconcile(t, fresh);
        assert!(kept[0].last.is_some());
    }
}
