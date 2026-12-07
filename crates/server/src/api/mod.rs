//! The JSON API under `/api`. Every route here needs the access key.

mod categories;
mod device;
mod graphs;
mod import;
mod maps;
mod messages;
mod projects;
mod rules;
mod sources;

use axum::Router;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::error::ApiError;

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .merge(categories::router())
        .merge(projects::router())
        .merge(graphs::router())
        .merge(maps::router())
        .merge(sources::router())
        .merge(messages::router())
        .merge(rules::router())
        .merge(import::router())
        .merge(device::router())
}

/// A new id. Version 7 ids sort by creation time.
pub(crate) fn new_id() -> String {
    Uuid::now_v7().to_string()
}

/// Trims `value` and checks it isn't blank or longer than `max` characters.
pub(crate) fn required(field: &str, value: &str, max: usize) -> Result<String, ApiError> {
    let value = optional(field, value, max)?;
    if value.is_empty() {
        return Err(ApiError::invalid(format!("{field} is required")));
    }
    Ok(value)
}

/// Trims `value` and checks it isn't longer than `max` characters. Blank is fine.
fn optional(field: &str, value: &str, max: usize) -> Result<String, ApiError> {
    let value = value.trim();
    if value.chars().count() > max {
        return Err(ApiError::invalid(format!(
            "{field} is longer than {max} characters"
        )));
    }
    Ok(value.to_owned())
}
