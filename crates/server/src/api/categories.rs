//! Categories group projects in the sidebar, for example University or Programming.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use super::{new_id, required};
use crate::error::{ApiError, is_foreign_key_violation};

const NAME_MAX: usize = 100;

#[derive(Debug, Serialize, sqlx::FromRow)]
struct Category {
    id: String,
    name: String,
    position: i64,
}

#[derive(Debug, Deserialize)]
struct CategoryInput {
    name: String,
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/categories", get(list).post(create))
        .route("/categories/{id}", put(update).delete(remove))
}

async fn list(State(db): State<SqlitePool>) -> Result<Json<Vec<Category>>, ApiError> {
    let categories = sqlx::query_as("SELECT id, name, position FROM categories ORDER BY position")
        .fetch_all(&db)
        .await?;
    Ok(Json(categories))
}

async fn create(
    State(db): State<SqlitePool>,
    Json(input): Json<CategoryInput>,
) -> Result<(StatusCode, Json<Category>), ApiError> {
    let name = required("name", &input.name, NAME_MAX)?;
    let category = sqlx::query_as(
        "INSERT INTO categories (id, name, position)
         VALUES (?1, ?2, (SELECT COALESCE(MAX(position) + 1, 0) FROM categories))
         RETURNING id, name, position",
    )
    .bind(new_id())
    .bind(name)
    .fetch_one(&db)
    .await?;
    Ok((StatusCode::CREATED, Json(category)))
}

async fn update(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
    Json(input): Json<CategoryInput>,
) -> Result<Json<Category>, ApiError> {
    let name = required("name", &input.name, NAME_MAX)?;
    sqlx::query_as("UPDATE categories SET name = ?2 WHERE id = ?1 RETURNING id, name, position")
        .bind(id)
        .bind(name)
        .fetch_optional(&db)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

async fn remove(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let result = sqlx::query("DELETE FROM categories WHERE id = ?1")
        .bind(id)
        .execute(&db)
        .await
        .map_err(|error| {
            if is_foreign_key_violation(&error) {
                ApiError::Conflict("the category still has projects")
            } else {
                error.into()
            }
        })?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
