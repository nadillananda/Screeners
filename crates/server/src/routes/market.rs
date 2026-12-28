use axum::Json;
use axum::extract::State;
use screeners_core::{Exchange, Screen, screen};
use serde::Serialize;

use crate::app::AppState;

#[derive(Serialize)]
pub struct SymbolInfo {
    id: String,
    exchange: Exchange,
    base: String,
    quote: String,
    /// Lets clients rank search results by how busy a pair is.
    quote_volume_24h: f64,
}

pub async fn symbols(State(state): State<AppState>) -> Json<Vec<SymbolInfo>> {
    let snap = state.snapshots.borrow().clone();
    let mut out: Vec<SymbolInfo> = snap
        .rows
        .iter()
        .map(|r| SymbolInfo {
            id: r.id.clone(),
            exchange: r.exchange,
            base: r.base.clone(),
            quote: r.quote.clone(),
            quote_volume_24h: r.quote_volume_24h,
        })
        .collect();
    out.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    Json(out)
}

#[derive(Serialize)]
pub struct Preset {
    slug: &'static str,
    name: &'static str,
    screen: Screen,
}

pub async fn presets() -> Json<Vec<Preset>> {
    Json(
        screen::presets()
            .into_iter()
            .map(|(slug, name, screen)| Preset { slug, name, screen })
            .collect(),
    )
}
