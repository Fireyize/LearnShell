//! The LearnShell server: stores learning data and serves the app.

mod api;
mod auth;
pub mod config;
pub mod db;
mod error;
pub mod pairing;

use std::sync::Arc;

use axum::{Json, Router, middleware, routing::get};
use serde::Serialize;
use sqlx::SqlitePool;

/// Builds the HTTP router. `/health` is open so monitors can reach it, and `/pair` so a new device
/// can trade `pairing_code` for its own key. `/api` needs `access_key` or a device key when an
/// access key is set.
pub fn app(
    db: SqlitePool,
    access_key: Option<&str>,
    pairing_code: Option<pairing::Code>,
) -> Router {
    let keys = auth::Keys {
        main: access_key.map(Arc::from),
        db: db.clone(),
    };
    let api = api::router()
        .with_state(db.clone())
        .layer(middleware::from_fn_with_state(keys, auth::require_key));
    Router::new()
        .route("/health", get(health))
        .merge(pairing::router(db, pairing_code))
        .nest("/api", api)
}

#[derive(Debug, Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: learnshell_core::VERSION,
    })
}
