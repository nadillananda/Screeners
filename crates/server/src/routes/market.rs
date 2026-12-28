use axum::Json;
use axum::extract::{Path, State};
use screeners_core::{CoinInfo, Exchange, Row, Screen, coin_for, screen};
use serde::Serialize;

use crate::app::AppState;
use crate::error::ApiError;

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

#[derive(Serialize)]
pub struct CoinOut {
    /// Market cap and supply, when CoinGecko knows the coin.
    coin: Option<CoinInfo>,
    /// Every tracked pair of the coin, busiest first.
    markets: Vec<Row>,
}

/// A coin by its symbol: what CoinGecko says about it, and its markets.
pub async fn coin(
    State(state): State<AppState>,
    Path(base): Path<String>,
) -> Result<Json<CoinOut>, ApiError> {
    let base = base.to_ascii_uppercase();
    if base.is_empty() || base.len() > 20 || !base.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ApiError::NotFound);
    }
    let snap = state.snapshots.borrow().clone();
    let coin = coin_for(&snap.coin_info, &base).cloned();
    let mut markets: Vec<Row> = snap.rows.iter().filter(|r| r.base == base).cloned().collect();
    markets.sort_by(|a, b| b.quote_volume_24h.total_cmp(&a.quote_volume_24h));
    if coin.is_none() && markets.is_empty() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(CoinOut { coin, markets }))
}
