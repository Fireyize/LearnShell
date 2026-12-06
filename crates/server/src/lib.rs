//! The LearnShell server: stores learning data and serves the app.

mod api;
mod auth;
pub mod config;
pub mod db;
mod error;

use std::sync::Arc;

use axum::{Json, Router, middleware, routing::get};
use serde::Serialize;
use sqlx::SqlitePool;

/// Builds the HTTP router. `/health` is open so monitors can reach it; `/api` needs `access_key`
/// when one is set.
pub fn app(db: SqlitePool, access_key: Option<&str>) -> Router {
    let key: Option<Arc<str>> = access_key.map(Arc::from);
    let api = api::router()
        .with_state(db)
        .layer(middleware::from_fn_with_state(key, auth::require_key));
    Router::new()
        .route("/health", get(health))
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
