//! Each project's knowledge base: its sources, in the order they're best learned in. A source keeps
//! its text, so every device and agent can read it.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use super::{new_id, optional, required};
use crate::error::{ApiError, is_foreign_key_violation};

const ID_MAX: usize = 100;
const TITLE_MAX: usize = 200;
const ORIGIN_MAX: usize = 2_000;
/// A whole textbook's text fits.
pub(super) const TEXT_MAX: usize = 5_000_000;
/// More than a course has.
const SOURCES_MAX: usize = 1_000;
const KINDS: [&str; 7] = [
    "pdf", "slides", "document", "image", "video", "web", "notes",
];

/// A source as the list shows it: everything but its text.
#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    project_id: String,
    title: String,
    kind: String,
    origin: String,
    /// How long its text is.
    chars: i64,
    position: i64,
    created_at: String,
    updated_at: String,
}

/// A whole source, with its text.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct Source {
    id: String,
    pub(super) project_id: String,
    #[serde(flatten)]
    #[sqlx(flatten)]
    fields: SourceInput,
    position: i64,
    created_at: String,
    updated_at: String,
}

/// What a client sends to add or change a source.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceInput {
    title: String,
    /// `pdf`, `slides`, `document`, `image`, `video`, `web` or `notes`.
    kind: String,
    /// A file name or an address; empty for notes.
    #[serde(default)]
    origin: String,
    #[serde(default)]
    text: String,
}

impl SourceInput {
    fn validated(self) -> Result<Self, ApiError> {
        let kind = required("kind", &self.kind, ID_MAX)?;
        if !KINDS.contains(&kind.as_str()) {
            return Err(ApiError::invalid(format!(
                "kind must be one of {}",
                KINDS.join(", ")
            )));
        }
        if self.text.chars().count() > TEXT_MAX {
            return Err(ApiError::invalid(format!(
                "a source's text is longer than {TEXT_MAX} characters"
            )));
        }
        Ok(Self {
            title: required("title", &self.title, TITLE_MAX)?,
            kind,
            origin: optional("origin", &self.origin, ORIGIN_MAX)?,
            text: self.text,
        })
    }
}

#[derive(Debug, Deserialize)]
struct Order {
    /// Every source of the project, in the new order.
    ids: Vec<String>,
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/projects/{project}/sources", get(list).post(create))
        .route("/projects/{project}/sources/order", put(reorder))
        .route("/projects/{project}/sources/texts", get(list_texts))
        .route("/projects/{project}/sources/by-idea", get(by_idea))
        .route(
            "/projects/{project}/sources/{source}",
            get(read).put(update).delete(remove),
        )
}

/// A project's sources without their text, in order.
async fn list(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
) -> Result<Json<Vec<Summary>>, ApiError> {
    let mut connection = db.acquire().await?;
    project_exists(&mut connection, &project).await?;
    let sources = sqlx::query_as(
        "SELECT id, project_id, title, kind, origin, length(text) AS chars, position, created_at,
                updated_at
         FROM sources WHERE project_id = ?1 ORDER BY position, created_at, id",
    )
    .bind(project)
    .fetch_all(&mut *connection)
    .await?;
    Ok(Json(sources))
}

/// A project's whole sources, with their text, in order: what its agents read.
async fn list_texts(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
) -> Result<Json<Vec<Source>>, ApiError> {
    let mut connection = db.acquire().await?;
    project_exists(&mut connection, &project).await?;
    let sources = sqlx::query_as(
        "SELECT id, project_id, title, kind, origin, text, position, created_at, updated_at
         FROM sources WHERE project_id = ?1 ORDER BY position, created_at, id",
    )
    .bind(project)
    .fetch_all(&mut *connection)
    .await?;
    Ok(Json(sources))
}

/// Where an idea's name comes up in the project's sources.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct IdeaSources {
    idea_id: String,
    /// The sources that mention it most, most mentions first.
    sources: Vec<Mention>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Mention {
    source_id: String,
    count: usize,
}

/// How many sources each idea lists at most.
const MENTIONS_MAX: usize = 5;

/// For each idea of the project, the sources that mention it by name. Until agents link ideas to
/// the sources they build them from, this is how an idea shows where its material is.
async fn by_idea(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
) -> Result<Json<Vec<IdeaSources>>, ApiError> {
    let mut connection = db.acquire().await?;
    project_exists(&mut connection, &project).await?;
    let ideas: Vec<(String, String)> =
        sqlx::query_as("SELECT id, title FROM ideas WHERE project_id = ?1 ORDER BY position")
            .bind(&project)
            .fetch_all(&mut *connection)
            .await?;
    let sources: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, text FROM sources WHERE project_id = ?1 ORDER BY position, created_at, id",
    )
    .bind(&project)
    .fetch_all(&mut *connection)
    .await?;
    Ok(Json(mentions(&ideas, &sources)))
}

fn mentions(ideas: &[(String, String)], sources: &[(String, String)]) -> Vec<IdeaSources> {
    let texts: Vec<(&str, String)> = sources
        .iter()
        .map(|(id, text)| (id.as_str(), text.to_lowercase()))
        .collect();
    ideas
        .iter()
        .filter_map(|(idea, title)| {
            let name = title.trim().to_lowercase();
            if name.is_empty() {
                return None;
            }
            let mut found: Vec<Mention> = texts
                .iter()
                .map(|(source, text)| Mention {
                    source_id: (*source).to_owned(),
                    count: count_word(text, &name),
                })
                .filter(|mention| mention.count > 0)
                .collect();
            // Stable, so equal counts keep the sources' own order.
            found.sort_by_key(|mention| std::cmp::Reverse(mention.count));
            found.truncate(MENTIONS_MAX);
            (!found.is_empty()).then(|| IdeaSources {
                idea_id: idea.clone(),
                sources: found,
            })
        })
        .collect()
}

/// How often `name` starts a word in `text`: "rule" counts in "rules" but not in "overrule".
fn count_word(text: &str, name: &str) -> usize {
    text.match_indices(name)
        .filter(|(at, _)| {
            !text[..*at]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
        })
        .count()
}

async fn read(
    State(db): State<SqlitePool>,
    Path((project, source)): Path<(String, String)>,
) -> Result<Json<Source>, ApiError> {
    sqlx::query_as(
        "SELECT id, project_id, title, kind, origin, text, position, created_at, updated_at
         FROM sources WHERE project_id = ?1 AND id = ?2",
    )
    .bind(project)
    .bind(source)
    .fetch_optional(&db)
    .await?
    .map(Json)
    .ok_or(ApiError::NotFound)
}

/// Adds a source at the end of the project's knowledge base.
async fn create(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
    Json(input): Json<SourceInput>,
) -> Result<(StatusCode, Json<Source>), ApiError> {
    let input = input.validated()?;
    let mut tx = db.begin().await?;
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sources WHERE project_id = ?1")
        .bind(&project)
        .fetch_one(&mut *tx)
        .await?;
    if usize::try_from(count).unwrap_or(usize::MAX) >= SOURCES_MAX {
        return Err(ApiError::invalid(format!(
            "a project takes at most {SOURCES_MAX} sources"
        )));
    }
    let source = sqlx::query_as(
        "INSERT INTO sources (id, project_id, title, kind, origin, text, position, created_at,
                              updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6,
                 (SELECT COALESCE(MAX(position) + 1, 0) FROM sources WHERE project_id = ?2),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         RETURNING id, project_id, title, kind, origin, text, position, created_at, updated_at",
    )
    .bind(new_id())
    .bind(&project)
    .bind(input.title)
    .bind(input.kind)
    .bind(input.origin)
    .bind(input.text)
    .fetch_one(&mut *tx)
    .await
    .map_err(no_such_project)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(source)))
}

/// Replaces a source's title, kind, origin and text.
async fn update(
    State(db): State<SqlitePool>,
    Path((project, source)): Path<(String, String)>,
    Json(input): Json<SourceInput>,
) -> Result<Json<Source>, ApiError> {
    let input = input.validated()?;
    sqlx::query_as(
        "UPDATE sources SET title = ?3, kind = ?4, origin = ?5, text = ?6,
                            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE project_id = ?1 AND id = ?2
         RETURNING id, project_id, title, kind, origin, text, position, created_at, updated_at",
    )
    .bind(project)
    .bind(source)
    .bind(input.title)
    .bind(input.kind)
    .bind(input.origin)
    .bind(input.text)
    .fetch_optional(&db)
    .await?
    .map(Json)
    .ok_or(ApiError::NotFound)
}

async fn remove(
    State(db): State<SqlitePool>,
    Path((project, source)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let removed = sqlx::query("DELETE FROM sources WHERE project_id = ?1 AND id = ?2")
        .bind(project)
        .bind(source)
        .execute(&db)
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Puts the project's sources in a new order. Every source must be named once.
async fn reorder(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
    Json(order): Json<Order>,
) -> Result<StatusCode, ApiError> {
    let mut tx = db.begin().await?;
    project_exists(&mut tx, &project).await?;
    let mut known: Vec<String> = sqlx::query_scalar("SELECT id FROM sources WHERE project_id = ?1")
        .bind(&project)
        .fetch_all(&mut *tx)
        .await?;
    let mut named = order.ids.clone();
    known.sort();
    named.sort();
    if known != named {
        return Err(ApiError::invalid("the order must name every source once"));
    }
    for (position, id) in order.ids.iter().enumerate() {
        sqlx::query("UPDATE sources SET position = ?3 WHERE project_id = ?1 AND id = ?2")
            .bind(&project)
            .bind(id)
            .bind(i64::try_from(position).unwrap_or(i64::MAX))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adds a source to the import's transaction, keeping its id, place and times.
pub(super) async fn import(db: &mut SqliteConnection, source: Source) -> Result<(), ApiError> {
    let fields = source.fields.validated()?;
    sqlx::query(
        "INSERT INTO sources (id, project_id, title, kind, origin, text, position, created_at,
                              updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )
    .bind(required("source id", &source.id, ID_MAX)?)
    .bind(source.project_id)
    .bind(fields.title)
    .bind(fields.kind)
    .bind(fields.origin)
    .bind(fields.text)
    .bind(source.position)
    .bind(required("source createdAt", &source.created_at, ID_MAX)?)
    .bind(required("source updatedAt", &source.updated_at, ID_MAX)?)
    .execute(db)
    .await
    .map_err(|error| {
        if is_foreign_key_violation(&error) {
            ApiError::invalid("a source names a project that isn't there")
        } else {
            error.into()
        }
    })?;
    Ok(())
}

async fn project_exists(db: &mut SqliteConnection, project: &str) -> Result<(), ApiError> {
    let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM projects WHERE id = ?1")
        .bind(project)
        .fetch_optional(db)
        .await?;
    found.map(|_| ()).ok_or(ApiError::NotFound)
}

fn no_such_project(error: sqlx::Error) -> ApiError {
    if is_foreign_key_violation(&error) {
        ApiError::NotFound
    } else {
        error.into()
    }
}

#[cfg(test)]
mod tests {
    use super::count_word;

    #[test]
    fn a_name_counts_only_where_a_word_starts() {
        assert_eq!(count_word("the chain rule, chain rules", "chain rule"), 2);
        assert_eq!(count_word("overrule", "rule"), 0);
        assert_eq!(count_word("über regel", "regel"), 1);
    }
}
