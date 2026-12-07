//! The LearnShell server: stores learning data and serves the app.

mod api;
mod auth;
pub mod config;
pub mod db;
mod error;
pub mod pairing;

use std::sync::Arc;

use axum::{Json, Router, extract::DefaultBodyLimit, middleware, response::Html, routing::get};
use serde::Serialize;
use sqlx::SqlitePool;

/// Room for a whole library, or a textbook's text in one source.
const BODY_MAX: usize = 64 * 1024 * 1024;

/// Builds the HTTP router. `/` shows a browser how to connect the app, `/health` is open so
/// monitors can reach it, and `/pair` so a new device can trade `pairing_code` for its own key.
/// `/api` needs `access_key` or a device key when an access key is set.
pub fn app(
    db: SqlitePool,
    access_key: Option<&str>,
    pairing_code: Option<pairing::Code>,
) -> Router {
    let keys = auth::Keys {
        main: access_key.map(Arc::from),
        db: db.clone(),
    };
    let pairing = pairing::Pairing::new(db.clone(), pairing_code);
    let api = api::router()
        .with_state(db)
        .merge(pairing.keyed_router())
        .layer(DefaultBodyLimit::max(BODY_MAX))
        .layer(middleware::from_fn_with_state(keys, auth::require_key));
    Router::new()
        .route("/", get(home))
        .route("/health", get(health))
        .merge(pairing.open_router())
        .nest("/api", api)
}

/// What a browser shows at the server's address, for example from Portainer's port link: how to
/// connect the app, with the address to copy.
async fn home() -> Html<&'static str> {
    Html(include_str!("home.html"))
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
