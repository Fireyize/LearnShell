//! The device that sends the request: it can remove its own key when it disconnects, so a key
//! left behind on an old computer stops working.

use axum::{Router, extract::State, http::HeaderMap, http::StatusCode, routing::delete};
use sqlx::SqlitePool;

use crate::{auth::bearer, error::ApiError, pairing::key_hash};

pub fn router() -> Router<SqlitePool> {
    Router::new().route("/device", delete(forget))
}

/// Removes the calling device's key. The server's own key isn't a device, so it stays.
async fn forget(State(db): State<SqlitePool>, headers: HeaderMap) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM devices WHERE key_hash = ?1")
        .bind(key_hash(bearer(&headers)))
        .execute(&db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
