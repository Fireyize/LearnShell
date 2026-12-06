//! Chat messages: the general chat, each project's own chat, and the lessons in a project. A
//! lesson's messages go through `/lessons/messages`, so a server from before lessons answers 404
//! instead of filing them in the project's chat.

use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteExecutor, SqlitePool};

use super::{new_id, optional, required};
use crate::error::{ApiError, is_foreign_key_violation};

const ID_MAX: usize = 100;
/// Long enough for any reply an agent writes in a chat.
const TEXT_MAX: usize = 200_000;
const NAME_MAX: usize = 100;
/// Enough files for one message, each with a name a file system takes.
const FILES_MAX: usize = 20;
const FILE_NAME_MAX: usize = 255;
/// Long enough for an idea's name.
const LESSON_MAX: usize = 200;

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub(super) id: String,
    #[serde(flatten)]
    #[sqlx(flatten)]
    fields: MessageInput,
    /// When it was written, like `2026-12-06T15:44:26.121Z`.
    pub(super) created_at: String,
}

/// What a client sends to add a message.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct MessageInput {
    /// `None` for the general chat.
    #[serde(default)]
    project_id: Option<String>,
    /// The lesson in the project this belongs to, named by its idea; `None` for a chat.
    #[serde(default)]
    lesson: Option<String>,
    /// `you` or `agent`.
    author: String,
    text: String,
    #[serde(default)]
    agent: String,
    #[serde(default)]
    model: String,
    /// The names of the files the learner attached.
    #[serde(default)]
    #[sqlx(json)]
    files: Vec<String>,
}

impl MessageInput {
    fn validated(self) -> Result<Self, ApiError> {
        if !matches!(self.author.as_str(), "you" | "agent") {
            return Err(ApiError::invalid("author must be you or agent"));
        }
        let project_id = self
            .project_id
            .map(|id| required("projectId", &id, ID_MAX))
            .transpose()?;
        let lesson = self
            .lesson
            .map(|lesson| required("lesson", &lesson, LESSON_MAX))
            .transpose()?;
        if lesson.is_some() && project_id.is_none() {
            return Err(ApiError::invalid("a lesson belongs to a project"));
        }
        if self.files.len() > FILES_MAX {
            return Err(ApiError::invalid(format!(
                "a message takes at most {FILES_MAX} files"
            )));
        }
        let files = self
            .files
            .iter()
            .map(|name| {
                let name = required("file name", name, FILE_NAME_MAX)?;
                if name.contains(['/', '\\']) {
                    return Err(ApiError::invalid("a file name can't contain a slash"));
                }
                Ok(name)
            })
            .collect::<Result<Vec<_>, _>>()?;
        // Files alone are a message too.
        let text = if files.is_empty() {
            required("text", &self.text, TEXT_MAX)?
        } else {
            optional("text", &self.text, TEXT_MAX)?
        };
        Ok(Self {
            project_id,
            lesson,
            author: self.author,
            text,
            agent: optional("agent", &self.agent, NAME_MAX)?,
            model: optional("model", &self.model, NAME_MAX)?,
            files,
        })
    }
}

/// The columns every query returns, as a literal so it can go into each query with `concat!`.
macro_rules! columns {
    () => {
        "id, project_id, lesson, author, text, agent, model, files, created_at"
    };
}

#[derive(Debug, Deserialize)]
struct Chat {
    /// The project whose chat to read; none means the general chat.
    project: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Lesson {
    project: String,
    /// The lesson to read; none means every lesson in the project.
    lesson: Option<String>,
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/messages", get(list).post(create).delete(clear))
        .route("/lessons/messages", get(list_lesson).post(create_lesson))
}

/// One chat's messages, oldest first.
async fn list(
    State(db): State<SqlitePool>,
    Query(chat): Query<Chat>,
) -> Result<Json<Vec<Message>>, ApiError> {
    let messages = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM messages WHERE project_id IS ?1 AND lesson IS NULL ORDER BY created_at, id"
    ))
    .bind(chat.project)
    .fetch_all(&db)
    .await?;
    Ok(Json(messages))
}

/// One lesson's messages, or every lesson's in the project, oldest first.
async fn list_lesson(
    State(db): State<SqlitePool>,
    Query(lesson): Query<Lesson>,
) -> Result<Json<Vec<Message>>, ApiError> {
    let messages = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM messages WHERE project_id = ?1 AND lesson IS NOT NULL AND (?2 IS NULL OR lesson = ?2)
         ORDER BY created_at, id"
    ))
    .bind(lesson.project)
    .bind(lesson.lesson)
    .fetch_all(&db)
    .await?;
    Ok(Json(messages))
}

async fn create(
    State(db): State<SqlitePool>,
    Json(input): Json<MessageInput>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    if input.lesson.is_some() {
        return Err(ApiError::invalid(
            "a lesson's messages go to /lessons/messages",
        ));
    }
    let message = insert(&db, &new_id(), input.validated()?, None).await?;
    Ok((StatusCode::CREATED, Json(message)))
}

async fn create_lesson(
    State(db): State<SqlitePool>,
    Json(input): Json<MessageInput>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    if input.lesson.is_none() {
        return Err(ApiError::invalid("lesson is required"));
    }
    let message = insert(&db, &new_id(), input.validated()?, None).await?;
    Ok((StatusCode::CREATED, Json(message)))
}

/// Removes one chat's messages, for example the general chat's once it moved to a server. Its
/// lessons stay.
async fn clear(
    State(db): State<SqlitePool>,
    Query(chat): Query<Chat>,
) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM messages WHERE project_id IS ?1 AND lesson IS NULL")
        .bind(chat.project)
        .execute(&db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adds a message to the import's transaction, keeping its id and time.
pub(super) async fn import<'c>(
    db: impl SqliteExecutor<'c>,
    message: Message,
) -> Result<Message, ApiError> {
    let id = required("message id", &message.id, ID_MAX)?;
    let created_at = required("message createdAt", &message.created_at, ID_MAX)?;
    insert(db, &id, message.fields.validated()?, Some(created_at)).await
}

/// Stores a message. Without `created_at`, it's written now.
async fn insert<'c>(
    db: impl SqliteExecutor<'c>,
    id: &str,
    input: MessageInput,
    created_at: Option<String>,
) -> Result<Message, ApiError> {
    sqlx::query_as(concat!(
        "INSERT INTO messages (id, project_id, lesson, author, text, agent, model, files, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                 COALESCE(?9, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')))
         RETURNING ",
        columns!()
    ))
    .bind(id)
    .bind(input.project_id)
    .bind(input.lesson)
    .bind(input.author)
    .bind(input.text)
    .bind(input.agent)
    .bind(input.model)
    .bind(sqlx::types::Json(input.files))
    .bind(created_at)
    .fetch_one(db)
    .await
    .map_err(|error| {
        if is_foreign_key_violation(&error) {
            ApiError::invalid("projectId doesn't name a project")
        } else {
            error.into()
        }
    })
}
