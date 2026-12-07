//! Chat messages: the general chat, each project's chats, and the lessons in a project. A project,
//! and the general chat, can have many chats; the one in use is the one written in last, and
//! starting a new one keeps the others to go back to. A lesson's messages go through
//! `/lessons/messages`, so a server from before lessons answers 404 instead of filing them in the
//! project's chat.

use axum::{
    Json, Router,
    extract::{Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqliteExecutor, SqlitePool};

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
/// How much of a chat's first message names it in the list of chats.
const TITLE_CHARS: usize = 80;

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
    /// The chat it belongs to. A new message without one goes to the chat in use.
    #[serde(default)]
    chat_id: Option<String>,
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
    /// How many tokens the agent's turn took, when it said.
    #[serde(default)]
    tokens: Option<i64>,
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
        let chat_id = self
            .chat_id
            .map(|id| required("chatId", &id, ID_MAX))
            .transpose()?;
        let lesson = self
            .lesson
            .map(|lesson| required("lesson", &lesson, LESSON_MAX))
            .transpose()?;
        if lesson.is_some() && project_id.is_none() {
            return Err(ApiError::invalid("a lesson belongs to a project"));
        }
        if lesson.is_some() && chat_id.is_some() {
            return Err(ApiError::invalid("a lesson isn't a chat"));
        }
        if self.tokens.is_some_and(|tokens| tokens < 0) {
            return Err(ApiError::invalid("tokens can't be negative"));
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
            chat_id,
            lesson,
            author: self.author,
            text,
            agent: optional("agent", &self.agent, NAME_MAX)?,
            model: optional("model", &self.model, NAME_MAX)?,
            files,
            tokens: self.tokens,
        })
    }
}

/// One conversation in a project, or in the general chat.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct Chat {
    id: String,
    /// `None` for the general chat.
    #[serde(default)]
    project_id: Option<String>,
    /// The learner's first words in it, to recognise it by.
    #[serde(default, skip_deserializing)]
    title: String,
    created_at: String,
    /// When it was last written in.
    updated_at: String,
}

/// The columns every query returns, as a literal so it can go into each query with `concat!`.
macro_rules! columns {
    () => {
        "id, project_id, chat_id, lesson, author, text, agent, model, files, tokens, created_at"
    };
}

#[derive(Debug, Deserialize)]
struct Where {
    /// The project whose chat to read; none means the general chat.
    project: Option<String>,
    /// Which of its chats; none means the one in use.
    chat: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Lesson {
    project: String,
    /// The lesson to read; none means every lesson in the project.
    lesson: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewChat {
    #[serde(default)]
    project_id: Option<String>,
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/chats", get(list_chats).post(new_chat))
        .route("/messages", get(list).post(create).delete(clear))
        .route("/lessons/messages", post(create_lesson).get(list_lesson))
}

/// A project's chats, or the general chat's, that have messages, last written in first.
async fn list_chats(
    State(db): State<SqlitePool>,
    Query(place): Query<Where>,
) -> Result<Json<Vec<Chat>>, ApiError> {
    let chats = sqlx::query_as(
        "SELECT id, project_id, created_at, updated_at,
                COALESCE((SELECT substr(text, 1, ?2) FROM messages
                          WHERE chat_id = chats.id AND author = 'you' AND text != ''
                          ORDER BY created_at, id LIMIT 1), '') AS title
         FROM chats
         WHERE project_id IS ?1 AND EXISTS (SELECT 1 FROM messages WHERE chat_id = chats.id)
         ORDER BY updated_at DESC, id DESC",
    )
    .bind(place.project)
    .bind(i64::try_from(TITLE_CHARS).unwrap_or(i64::MAX))
    .fetch_all(&db)
    .await?;
    Ok(Json(chats))
}

/// Starts a fresh chat, which is the one in use from now on. If the chat in use is still empty,
/// that one is it.
async fn new_chat(
    State(db): State<SqlitePool>,
    Json(input): Json<NewChat>,
) -> Result<Json<Chat>, ApiError> {
    let project = input
        .project_id
        .map(|id| required("projectId", &id, ID_MAX))
        .transpose()?;
    let mut tx = db.begin().await?;
    let id = match in_use(&mut *tx, project.as_deref()).await? {
        Some(id) if !has_messages(&mut *tx, &id).await? => id,
        _ => create_chat(&mut tx, project.as_deref()).await?,
    };
    let chat = sqlx::query_as(
        "SELECT id, project_id, created_at, updated_at, '' AS title FROM chats WHERE id = ?1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(chat))
}

/// One chat's messages, oldest first: the chat asked for, or the one in use.
async fn list(
    State(db): State<SqlitePool>,
    Query(place): Query<Where>,
) -> Result<Json<Vec<Message>>, ApiError> {
    let mut connection = db.acquire().await?;
    let chat = match place.chat {
        Some(chat) => Some(chat),
        None => in_use(&mut *connection, place.project.as_deref()).await?,
    };
    let messages = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM messages WHERE chat_id = ?1 AND project_id IS ?2 ORDER BY created_at, id"
    ))
    .bind(chat)
    .bind(place.project)
    .fetch_all(&mut *connection)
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
    let mut tx = db.begin().await?;
    let message = insert(&mut tx, &new_id(), input.validated()?, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(message)))
}

async fn create_lesson(
    State(db): State<SqlitePool>,
    Json(input): Json<MessageInput>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    if input.lesson.is_none() {
        return Err(ApiError::invalid("lesson is required"));
    }
    let mut tx = db.begin().await?;
    let message = insert(&mut tx, &new_id(), input.validated()?, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(message)))
}

/// Removes every chat of a project, or of the general chat, for example the general chat's once
/// it moved to a server. Its lessons stay.
async fn clear(
    State(db): State<SqlitePool>,
    Query(place): Query<Where>,
) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM chats WHERE project_id IS ?1")
        .bind(place.project)
        .execute(&db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adds a chat to the import's transaction, keeping its id and times.
pub(super) async fn import_chat(db: &mut SqliteConnection, chat: Chat) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO chats (id, project_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(required("chat id", &chat.id, ID_MAX)?)
    .bind(chat.project_id)
    .bind(required("chat createdAt", &chat.created_at, ID_MAX)?)
    .bind(required("chat updatedAt", &chat.updated_at, ID_MAX)?)
    .execute(db)
    .await
    .map_err(|error| {
        if is_foreign_key_violation(&error) {
            ApiError::invalid("a chat names a project that isn't there")
        } else {
            error.into()
        }
    })?;
    Ok(())
}

/// Adds a message to the import's transaction, keeping its id and time. A chat message from before
/// there were several chats goes to the chat in use.
pub(super) async fn import(db: &mut SqliteConnection, message: Message) -> Result<(), ApiError> {
    let id = required("message id", &message.id, ID_MAX)?;
    let created_at = required("message createdAt", &message.created_at, ID_MAX)?;
    insert(db, &id, message.fields.validated()?, Some(created_at)).await?;
    Ok(())
}

/// Stores a message, in its chat unless it's a lesson's. Without `created_at`, it's written now.
async fn insert(
    db: &mut SqliteConnection,
    id: &str,
    mut input: MessageInput,
    created_at: Option<String>,
) -> Result<Message, ApiError> {
    if input.lesson.is_none() {
        let project = input.project_id.clone();
        input.chat_id = Some(match input.chat_id.take() {
            Some(chat) => checked_chat(&mut *db, &chat, project.as_deref()).await?,
            None => match in_use(&mut *db, project.as_deref()).await? {
                Some(chat) => chat,
                None => create_chat(&mut *db, project.as_deref()).await?,
            },
        });
    }
    let message: Message = sqlx::query_as(concat!(
        "INSERT INTO messages
             (id, project_id, chat_id, lesson, author, text, agent, model, files, tokens, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                 COALESCE(?11, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')))
         RETURNING ",
        columns!()
    ))
    .bind(id)
    .bind(input.project_id)
    .bind(input.chat_id)
    .bind(input.lesson)
    .bind(input.author)
    .bind(input.text)
    .bind(input.agent)
    .bind(input.model)
    .bind(sqlx::types::Json(input.files))
    .bind(input.tokens)
    .bind(created_at)
    .fetch_one(&mut *db)
    .await
    .map_err(no_such_project)?;
    if let Some(chat) = &message.fields.chat_id {
        sqlx::query("UPDATE chats SET updated_at = MAX(updated_at, ?2) WHERE id = ?1")
            .bind(chat)
            .bind(&message.created_at)
            .execute(&mut *db)
            .await?;
    }
    Ok(message)
}

/// `chat`, once it's known to be a chat of `project`.
async fn checked_chat(
    db: impl SqliteExecutor<'_>,
    chat: &str,
    project: Option<&str>,
) -> Result<String, ApiError> {
    let belongs: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM chats WHERE id = ?1 AND project_id IS ?2")
            .bind(chat)
            .bind(project)
            .fetch_optional(db)
            .await?;
    belongs
        .map(|_| chat.to_owned())
        .ok_or_else(|| ApiError::invalid("chatId doesn't name a chat here"))
}

/// The chat in use: the one written in last.
async fn in_use(
    db: impl SqliteExecutor<'_>,
    project: Option<&str>,
) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM chats WHERE project_id IS ?1
         ORDER BY updated_at DESC, created_at DESC, id DESC LIMIT 1",
    )
    .bind(project)
    .fetch_optional(db)
    .await?)
}

async fn has_messages(db: impl SqliteExecutor<'_>, chat: &str) -> Result<bool, ApiError> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM messages WHERE chat_id = ?1 LIMIT 1")
            .bind(chat)
            .fetch_optional(db)
            .await?;
    Ok(found.is_some())
}

/// A new chat, which is the one in use from now on. Chats left empty go, since nobody can see them.
async fn create_chat(db: &mut SqliteConnection, project: Option<&str>) -> Result<String, ApiError> {
    sqlx::query(
        "DELETE FROM chats WHERE project_id IS ?1
         AND NOT EXISTS (SELECT 1 FROM messages WHERE chat_id = chats.id)",
    )
    .bind(project)
    .execute(&mut *db)
    .await?;
    let id = new_id();
    sqlx::query(
        "INSERT INTO chats (id, project_id, created_at, updated_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(&id)
    .bind(project)
    .execute(&mut *db)
    .await
    .map_err(no_such_project)?;
    Ok(id)
}

fn no_such_project(error: sqlx::Error) -> ApiError {
    if is_foreign_key_violation(&error) {
        ApiError::invalid("projectId doesn't name a project")
    } else {
        error.into()
    }
}
