//! Alerts on saved screens and the events they produce.

use screeners_core::Screen;
use sqlx::Row as _;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{Store, StoreError};

/// Most alerts one user can have.
pub const MAX_ALERTS: i64 = 20;
/// Consecutive failed deliveries before a webhook is paused.
pub const MAX_WEBHOOK_FAILURES: i32 = 10;

#[derive(Debug, Clone)]
pub struct Alert {
    pub id: Uuid,
    pub user_id: Uuid,
    pub screen_id: Uuid,
    pub screen_slug: String,
    pub screen_name: String,
    pub screen: Screen,
    pub on_enter: bool,
    pub on_leave: bool,
    pub active: bool,
    /// Also send to the user's devices with Web Push.
    pub push: bool,
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    pub webhook_failures: i32,
    pub webhook_error: Option<String>,
    /// Pause after the first check that finds something.
    pub once: bool,
    /// Switch off at this time.
    pub ends_at: Option<OffsetDateTime>,
    /// Why the engine paused it: `fired` (a once alert) or `ended`.
    pub paused_reason: Option<String>,
    pub created_at: OffsetDateTime,
}

impl Alert {
    pub fn webhook_paused(&self) -> bool {
        self.webhook_failures >= MAX_WEBHOOK_FAILURES
    }
}

#[derive(Debug, Clone)]
pub struct NewAlertEvent {
    pub alert_id: Uuid,
    pub user_id: Uuid,
    pub pair_id: String,
    /// `enter` or `leave`.
    pub kind: &'static str,
    pub price: f64,
}

#[derive(Debug, Clone)]
pub struct AlertEventRow {
    pub id: i64,
    pub alert_id: Uuid,
    pub screen_name: String,
    pub pair_id: String,
    pub kind: String,
    pub price: f64,
    pub created_at: OffsetDateTime,
}

/// Fields that can change on an existing alert. `None` leaves a field alone.
#[derive(Debug, Default)]
pub struct AlertPatch {
    pub on_enter: Option<bool>,
    pub on_leave: Option<bool>,
    pub active: Option<bool>,
    pub push: Option<bool>,
    /// `Some(None)` removes the webhook.
    pub webhook: Option<Option<(String, String)>>,
    pub once: Option<bool>,
    /// `Some(None)` removes the end date.
    pub ends_at: Option<Option<OffsetDateTime>>,
}

const SELECT: &str =
    "SELECT a.id, a.user_id, a.screen_id, s.slug, s.name, s.definition, a.on_enter,
    a.on_leave, a.active, a.push, a.webhook_url, a.webhook_secret, a.webhook_failures, a.webhook_error,
    a.once, a.ends_at, a.paused_reason, a.created_at
    FROM alerts a JOIN screens s ON s.id = a.screen_id";

fn alert(r: &sqlx::postgres::PgRow) -> Result<Alert, StoreError> {
    Ok(Alert {
        id: r.try_get("id")?,
        user_id: r.try_get("user_id")?,
        screen_id: r.try_get("screen_id")?,
        screen_slug: r.try_get("slug")?,
        screen_name: r.try_get("name")?,
        screen: serde_json::from_value(r.try_get("definition")?)?,
        on_enter: r.try_get("on_enter")?,
        on_leave: r.try_get("on_leave")?,
        active: r.try_get("active")?,
        push: r.try_get("push")?,
        webhook_url: r.try_get("webhook_url")?,
        webhook_secret: r.try_get("webhook_secret")?,
        webhook_failures: r.try_get("webhook_failures")?,
        webhook_error: r.try_get("webhook_error")?,
        once: r.try_get("once")?,
        ends_at: r.try_get("ends_at")?,
        paused_reason: r.try_get("paused_reason")?,
        created_at: r.try_get("created_at")?,
    })
}

impl Store {
    /// Creates (or turns back on) the user's alert for a screen. Returns
    /// `None` when the user already has the maximum number of alerts.
    pub async fn upsert_alert(
        &self,
        user_id: Uuid,
        screen_id: Uuid,
        on_enter: bool,
        on_leave: bool,
    ) -> Result<Option<Alert>, StoreError> {
        let row = sqlx::query(
            "INSERT INTO alerts (id, user_id, screen_id, on_enter, on_leave)
             SELECT $1, $2, $3, $4, $5
             WHERE EXISTS (SELECT 1 FROM alerts WHERE user_id = $2 AND screen_id = $3)
                OR (SELECT count(*) FROM alerts WHERE user_id = $2) < $6
             ON CONFLICT (user_id, screen_id) DO UPDATE
             SET on_enter = EXCLUDED.on_enter, on_leave = EXCLUDED.on_leave, active = true,
                 paused_reason = NULL
             RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(screen_id)
        .bind(on_enter)
        .bind(on_leave)
        .bind(MAX_ALERTS)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => self.alert(user_id, r.try_get("id")?).await,
            None => Ok(None),
        }
    }

    pub async fn alert(&self, user_id: Uuid, id: Uuid) -> Result<Option<Alert>, StoreError> {
        let row = sqlx::query(&format!("{SELECT} WHERE a.id = $1 AND a.user_id = $2"))
            .bind(id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(alert).transpose()
    }

    pub async fn alerts_for(&self, user_id: Uuid) -> Result<Vec<Alert>, StoreError> {
        let rows = sqlx::query(&format!("{SELECT} WHERE a.user_id = $1 ORDER BY a.created_at"))
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(alert).collect()
    }

    /// Every active alert, for the alert engine.
    pub async fn active_alerts(&self) -> Result<Vec<Alert>, StoreError> {
        let rows = sqlx::query(&format!("{SELECT} WHERE a.active")).fetch_all(&self.pool).await?;
        rows.iter().map(alert).collect()
    }

    pub async fn update_alert(
        &self,
        user_id: Uuid,
        id: Uuid,
        patch: AlertPatch,
    ) -> Result<Option<Alert>, StoreError> {
        let (set_ends, ends_at) = match patch.ends_at {
            Some(v) => (true, v),
            None => (false, None),
        };
        let (set_webhook, url, secret) = match patch.webhook {
            Some(Some((url, secret))) => (true, Some(url), Some(secret)),
            Some(None) => (true, None, None),
            None => (false, None, None),
        };
        sqlx::query(
            "UPDATE alerts SET
               on_enter = coalesce($3, on_enter),
               on_leave = coalesce($4, on_leave),
               active = coalesce($5, active),
               webhook_url = CASE WHEN $6 THEN $7 ELSE webhook_url END,
               webhook_secret = CASE WHEN $6 THEN $8 ELSE webhook_secret END,
               webhook_failures = CASE WHEN $6 THEN 0 ELSE webhook_failures END,
               webhook_error = CASE WHEN $6 THEN NULL ELSE webhook_error END,
               push = coalesce($9, push),
               once = coalesce($10, once),
               ends_at = CASE WHEN $11 THEN $12 ELSE ends_at END,
               paused_reason = CASE WHEN $5 IS NOT NULL THEN NULL ELSE paused_reason END
             WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .bind(patch.on_enter)
        .bind(patch.on_leave)
        .bind(patch.active)
        .bind(set_webhook)
        .bind(url)
        .bind(secret)
        .bind(patch.push)
        .bind(patch.once)
        .bind(set_ends)
        .bind(ends_at)
        .execute(&self.pool)
        .await?;
        self.alert(user_id, id).await
    }

    /// Pauses alerts the engine is done with, saying why (`fired` or `ended`).
    pub async fn pause_alerts(&self, ids: &[Uuid], reason: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE alerts SET active = false, paused_reason = $2 WHERE id = ANY($1)")
            .bind(ids)
            .bind(reason)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Records a webhook delivery. Returns the new failure count.
    pub async fn record_webhook(&self, id: Uuid, error: Option<&str>) -> Result<i32, StoreError> {
        let row = sqlx::query(
            "UPDATE alerts SET
               webhook_failures = CASE WHEN $2::text IS NULL THEN 0 ELSE webhook_failures + 1 END,
               webhook_error = $2
             WHERE id = $1 RETURNING webhook_failures",
        )
        .bind(id)
        .bind(error)
        .fetch_optional(&self.pool)
        .await?;
        Ok(match row {
            Some(r) => r.try_get("webhook_failures")?,
            None => 0,
        })
    }

    pub async fn delete_alert(&self, user_id: Uuid, id: Uuid) -> Result<bool, StoreError> {
        let done = sqlx::query("DELETE FROM alerts WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn insert_alert_events(&self, events: &[NewAlertEvent]) -> Result<(), StoreError> {
        if events.is_empty() {
            return Ok(());
        }
        let alert_ids: Vec<Uuid> = events.iter().map(|e| e.alert_id).collect();
        let user_ids: Vec<Uuid> = events.iter().map(|e| e.user_id).collect();
        let pairs: Vec<&str> = events.iter().map(|e| e.pair_id.as_str()).collect();
        let kinds: Vec<&str> = events.iter().map(|e| e.kind).collect();
        let prices: Vec<f64> = events.iter().map(|e| e.price).collect();
        sqlx::query(
            "INSERT INTO alert_events (alert_id, user_id, pair_id, kind, price)
             SELECT * FROM UNNEST($1::uuid[], $2::uuid[], $3::text[], $4::text[], $5::float8[])",
        )
        .bind(&alert_ids)
        .bind(&user_ids)
        .bind(&pairs)
        .bind(&kinds)
        .bind(&prices)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn alert_events(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<Vec<AlertEventRow>, StoreError> {
        let rows = sqlx::query(
            "SELECT e.id, e.alert_id, s.name, e.pair_id, e.kind, e.price, e.created_at
             FROM alert_events e JOIN alerts a ON a.id = e.alert_id JOIN screens s ON s.id = a.screen_id
             WHERE e.user_id = $1 ORDER BY e.created_at DESC LIMIT $2",
        )
        .bind(user_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(AlertEventRow {
                    id: r.try_get("id")?,
                    alert_id: r.try_get("alert_id")?,
                    screen_name: r.try_get("name")?,
                    pair_id: r.try_get("pair_id")?,
                    kind: r.try_get("kind")?,
                    price: r.try_get("price")?,
                    created_at: r.try_get("created_at")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(Into::into)
    }

    /// Deletes events older than `days`.
    pub async fn prune_alert_events(&self, days: i32) -> Result<u64, StoreError> {
        let done = sqlx::query(
            "DELETE FROM alert_events WHERE created_at < now() - make_interval(days => $1)",
        )
        .bind(days)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }
}
