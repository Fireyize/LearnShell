//! The learner's standing rules for the agents: what they asked an agent to keep doing or stop
//! doing, added to the prompts the app ships with. Agents only propose rules in their messages; a
//! rule is saved here when the learner says yes, or written by hand.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use super::{new_id, required};
use crate::error::ApiError;

const ID_MAX: usize = 100;
/// Room for a rule with its reason, written out in full.
const TEXT_MAX: usize = 10_000;
/// Every agent, the general chat, the project chats, the teacher.
const SCOPES: [&str; 4] = ["all", "general", "project", "lesson"];

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct Rule {
    id: String,
    #[serde(flatten)]
    #[sqlx(flatten)]
    fields: RuleInput,
    position: i64,
    created_at: String,
}

/// What a client sends to add or change a rule.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub(super) struct RuleInput {
    /// `all`, `general`, `project` or `lesson`.
    scope: String,
    text: String,
}

impl RuleInput {
    fn validated(self) -> Result<Self, ApiError> {
        if !SCOPES.contains(&self.scope.as_str()) {
            return Err(ApiError::invalid(format!(
                "scope must be one of {}",
                SCOPES.join(", ")
            )));
        }
        Ok(Self {
            scope: self.scope,
            text: required("text", &self.text, TEXT_MAX)?,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewRule {
    #[serde(flatten)]
    fields: RuleInput,
    /// The agent's message that proposed it, which is marked saved.
    #[serde(default)]
    message_id: Option<String>,
}

/// What the learner did with the rule a message proposed.
#[derive(Debug, Deserialize)]
struct Decision {
    /// `saved` or `dismissed`.
    state: String,
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/rules", get(list).post(create))
        .route("/rules/{id}", put(update).delete(remove))
        .route("/messages/{id}/rule", put(decide))
}

async fn list(State(db): State<SqlitePool>) -> Result<Json<Vec<Rule>>, ApiError> {
    let rules = sqlx::query_as(
        "SELECT id, scope, text, position, created_at FROM rules
         ORDER BY position, created_at, id",
    )
    .fetch_all(&db)
    .await?;
    Ok(Json(rules))
}

/// Adds a rule at the end, and marks the message that proposed it, if any, as saved.
async fn create(
    State(db): State<SqlitePool>,
    Json(input): Json<NewRule>,
) -> Result<(StatusCode, Json<Rule>), ApiError> {
    let fields = input.fields.validated()?;
    let mut tx = db.begin().await?;
    if let Some(message) = input.message_id {
        mark(&mut tx, &message, "saved").await?;
    }
    let rule = sqlx::query_as(
        "INSERT INTO rules (id, scope, text, position, created_at)
         VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(position) + 1, 0) FROM rules),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         RETURNING id, scope, text, position, created_at",
    )
    .bind(new_id())
    .bind(fields.scope)
    .bind(fields.text)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

async fn update(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
    Json(input): Json<RuleInput>,
) -> Result<Json<Rule>, ApiError> {
    let fields = input.validated()?;
    sqlx::query_as(
        "UPDATE rules SET scope = ?2, text = ?3 WHERE id = ?1
         RETURNING id, scope, text, position, created_at",
    )
    .bind(id)
    .bind(fields.scope)
    .bind(fields.text)
    .fetch_optional(&db)
    .await?
    .map(Json)
    .ok_or(ApiError::NotFound)
}

async fn remove(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let removed = sqlx::query("DELETE FROM rules WHERE id = ?1")
        .bind(id)
        .execute(&db)
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Marks what the learner did with the rule an agent's message proposed.
async fn decide(
    State(db): State<SqlitePool>,
    Path(message): Path<String>,
    Json(decision): Json<Decision>,
) -> Result<StatusCode, ApiError> {
    let mut connection = db.acquire().await?;
    mark(&mut connection, &message, &decision.state).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn mark(db: &mut SqliteConnection, message: &str, state: &str) -> Result<(), ApiError> {
    if !matches!(state, "saved" | "dismissed") {
        return Err(ApiError::invalid("state must be saved or dismissed"));
    }
    let marked =
        sqlx::query("UPDATE messages SET rule_state = ?2 WHERE id = ?1 AND author = 'agent'")
            .bind(message)
            .bind(state)
            .execute(db)
            .await?
            .rows_affected();
    if marked == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

/// Adds a rule to the import's transaction, keeping its id, place and time.
pub(super) async fn import(db: &mut SqliteConnection, rule: Rule) -> Result<(), ApiError> {
    let fields = rule.fields.validated()?;
    sqlx::query(
        "INSERT INTO rules (id, scope, text, position, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(required("rule id", &rule.id, ID_MAX)?)
    .bind(fields.scope)
    .bind(fields.text)
    .bind(rule.position)
    .bind(required("rule createdAt", &rule.created_at, ID_MAX)?)
    .execute(db)
    .await?;
    Ok(())
}
