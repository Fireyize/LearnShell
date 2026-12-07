//! Moves a whole library in at once, for example from the app on a PC to the server. Ids are kept,
//! so anything that points at a project still finds it, and chat messages keep their time.

use std::collections::HashMap;

use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use serde::Deserialize;
use sqlx::SqlitePool;

use super::{
    graphs::{self, Graph},
    maps::{self, Map},
    messages::{self, Chat, Message},
    projects::{self, Project},
    required,
    rules::{self, Rule},
    sources::{self, Source},
};
use crate::error::{ApiError, is_unique_violation};

const ID_MAX: usize = 100;
const NAME_MAX: usize = 100;

#[derive(Debug, Deserialize)]
struct Library {
    categories: Vec<CategoryImport>,
    projects: Vec<Project>,
    /// The projects' idea graphs. Optional, so a library from before ideas were stored still
    /// imports.
    #[serde(default)]
    graphs: Vec<Graph>,
    /// The ideas' inner maps. Optional, so a library from before maps were stored still imports.
    #[serde(default)]
    maps: Vec<Map>,
    /// The projects' knowledge bases. Optional, so a library from before sources were stored
    /// still imports.
    #[serde(default)]
    sources: Vec<Source>,
    /// The chats the messages belong to. Optional, so a library from before there were several
    /// chats still imports: its messages go to the chat in use.
    #[serde(default)]
    chats: Vec<Chat>,
    /// Optional, so a library from before chats were stored still imports.
    #[serde(default)]
    messages: Vec<Message>,
    /// The learner's standing rules for the agents. Optional, so a library from before rules were
    /// stored still imports.
    #[serde(default)]
    rules: Vec<Rule>,
}

#[derive(Debug, Deserialize)]
struct CategoryImport {
    id: String,
    name: String,
}

pub fn router() -> Router<SqlitePool> {
    Router::new().route("/import", post(import))
}

/// Adds every category, project, source, graph, map, chat, message and rule in one transaction: all of it or nothing. A category whose name
/// already exists here is joined with that one, and new categories go to the end in the given order.
/// A project or message id that already exists here stops the import with 409.
async fn import(
    State(db): State<SqlitePool>,
    Json(library): Json<Library>,
) -> Result<StatusCode, ApiError> {
    let mut tx = db.begin().await?;
    let mut category_ids = HashMap::new();

    for category in library.categories {
        let id = required("category id", &category.id, ID_MAX)?;
        let name = required("category name", &category.name, NAME_MAX)?;
        let existing: Option<String> =
            sqlx::query_scalar("SELECT id FROM categories WHERE name = ?1")
                .bind(&name)
                .fetch_optional(&mut *tx)
                .await?;
        if existing.is_none() {
            sqlx::query(
                "INSERT INTO categories (id, name, position)
                 VALUES (?1, ?2, (SELECT COALESCE(MAX(position) + 1, 0) FROM categories))",
            )
            .bind(&id)
            .bind(name)
            .execute(&mut *tx)
            .await
            .map_err(already_here)?;
        }
        category_ids.insert(id.clone(), existing.unwrap_or(id));
    }

    for project in library.projects {
        let id = required("project id", &project.id, ID_MAX)?;
        let mut fields = project.fields;
        if let Some(kept) = category_ids.get(&fields.category_id) {
            fields.category_id.clone_from(kept);
        }
        projects::write(&mut *tx, projects::INSERT, id, fields.validated()?)
            .await
            .map_err(|error| match error {
                ApiError::Database(error) => already_here(error),
                other => other,
            })?;
    }

    for source in library.sources {
        sources::import(&mut tx, source)
            .await
            .map_err(|error| match error {
                ApiError::Database(error) => already_here(error),
                other => other,
            })?;
    }

    // After the sources, since ideas name the sources they were built from.
    for graph in library.graphs {
        graphs::write(&mut tx, graph)
            .await
            .map_err(|error| match error {
                ApiError::NotFound => ApiError::invalid("a graph names a project that isn't there"),
                other => other,
            })?;
    }

    // After the graphs, since a map belongs to an idea.
    for map in library.maps {
        maps::write(&mut tx, map)
            .await
            .map_err(|error| match error {
                ApiError::NotFound => ApiError::invalid("a map names an idea that isn't there"),
                other => other,
            })?;
    }

    for chat in library.chats {
        messages::import_chat(&mut tx, chat)
            .await
            .map_err(|error| match error {
                ApiError::Database(error) => already_here(error),
                other => other,
            })?;
    }

    for message in library.messages {
        messages::import(&mut tx, message)
            .await
            .map_err(|error| match error {
                ApiError::Database(error) => already_here(error),
                other => other,
            })?;
    }

    for rule in library.rules {
        rules::import(&mut tx, rule)
            .await
            .map_err(|error| match error {
                ApiError::Database(error) => already_here(error),
                other => other,
            })?;
    }

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn already_here(error: sqlx::Error) -> ApiError {
    if is_unique_violation(&error) {
        ApiError::Conflict("the server already has some of this data")
    } else {
        error.into()
    }
}
