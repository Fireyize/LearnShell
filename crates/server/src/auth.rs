//! The access key every client sends as `Authorization: Bearer <key>`: the server's own key, or
//! one a device got by pairing.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{HeaderMap, header::AUTHORIZATION},
    middleware::Next,
    response::Response,
};
use sqlx::SqlitePool;
use subtle::ConstantTimeEq;

use crate::{error::ApiError, pairing::key_hash};

#[derive(Clone)]
pub struct Keys {
    /// The server's own key. `None` lets everything through; the config allows that only on a
    /// loopback address.
    pub main: Option<Arc<str>>,
    pub db: SqlitePool,
}

/// Lets a request through only with the server's key or a paired device's key.
pub async fn require_key(
    State(keys): State<Keys>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if let Some(main) = keys.main {
        let sent = bearer(request.headers());
        // Constant time, so response timing reveals nothing about the key.
        let is_main = bool::from(sent.as_bytes().ct_eq(main.as_bytes()));
        if !is_main && !is_device(&keys.db, sent).await? {
            return Err(ApiError::Unauthorized);
        }
    }
    Ok(next.run(request).await)
}

/// The key sent as `Authorization: Bearer <key>`, or "" when there is none.
pub fn bearer(headers: &HeaderMap) -> &str {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default()
}

async fn is_device(db: &SqlitePool, key: &str) -> Result<bool, ApiError> {
    if key.is_empty() {
        return Ok(false);
    }
    let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM devices WHERE key_hash = ?1")
        .bind(key_hash(key))
        .fetch_optional(db)
        .await?;
    Ok(found.is_some())
}
