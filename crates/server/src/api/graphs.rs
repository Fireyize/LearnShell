//! Each project's idea graph: the ideas it's made of, which ideas build on which, and the idea the
//! learner is working on now.

use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use super::{optional, required};
use crate::error::ApiError;

const ID_MAX: usize = 100;
const TITLE_MAX: usize = 200;
const ICON_MAX: usize = 64;
/// More ideas than a course has, few enough to check in one go.
const IDEAS_MAX: usize = 1_000;
const STATES: [&str; 3] = ["new", "fading", "solid"];

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Graph {
    pub(super) project_id: String,
    #[serde(flatten)]
    fields: GraphInput,
}

/// What a client sends to replace a project's graph.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GraphInput {
    /// The idea the learner is working on now.
    #[serde(default)]
    current: Option<String>,
    /// In the order they're shown and taught.
    ideas: Vec<Idea>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Idea {
    id: String,
    title: String,
    /// An icon name the app knows, for example `mountain`.
    icon: String,
    /// `new`, `fading` or `solid`: how well the learner holds it, judged from their answers. Left
    /// out of a write, an idea keeps what was known about it, and a new idea starts as `new`.
    #[serde(default)]
    state: Option<String>,
    /// The ideas in the same graph this one builds on.
    #[serde(default)]
    builds_on: Vec<String>,
}

impl GraphInput {
    /// Trims every field and rejects a graph the app couldn't show: an id twice, a link to an
    /// idea that isn't there, or ideas that build on each other in a circle.
    fn validated(self) -> Result<Self, ApiError> {
        if self.ideas.len() > IDEAS_MAX {
            return Err(ApiError::invalid(format!(
                "a graph takes at most {IDEAS_MAX} ideas"
            )));
        }
        let mut ids = HashSet::new();
        let mut ideas = Vec::with_capacity(self.ideas.len());
        for idea in self.ideas {
            let id = required("idea id", &idea.id, ID_MAX)?;
            if !ids.insert(id.clone()) {
                return Err(ApiError::invalid(format!(
                    "the idea id {id} is there twice"
                )));
            }
            let state = idea
                .state
                .map(|state| {
                    let state = optional("idea state", &state, ID_MAX)?;
                    if STATES.contains(&state.as_str()) {
                        Ok(state)
                    } else {
                        Err(ApiError::invalid("idea state must be new, fading or solid"))
                    }
                })
                .transpose()?;
            ideas.push(Idea {
                id,
                title: required("idea title", &idea.title, TITLE_MAX)?,
                icon: required("idea icon", &idea.icon, ICON_MAX)?,
                state,
                builds_on: idea.builds_on,
            });
        }
        for idea in &mut ideas {
            let mut seen = HashSet::new();
            let mut builds_on = Vec::new();
            for other in &idea.builds_on {
                let other = other.trim();
                if other == idea.id {
                    return Err(ApiError::invalid(format!(
                        "the idea {} can't build on itself",
                        idea.id
                    )));
                }
                if !ids.contains(other) {
                    return Err(ApiError::invalid(format!(
                        "the idea {} builds on {other}, which isn't in the graph",
                        idea.id
                    )));
                }
                if seen.insert(other) {
                    builds_on.push(other.to_owned());
                }
            }
            idea.builds_on = builds_on;
        }
        if let Some(idea) = in_a_circle(&ideas) {
            return Err(ApiError::invalid(format!(
                "the idea {idea} ends up building on itself"
            )));
        }
        let current = self
            .current
            .map(|id| required("current", &id, ID_MAX))
            .transpose()?;
        if current.as_ref().is_some_and(|id| !ids.contains(id)) {
            return Err(ApiError::invalid(
                "current must be one of the graph's ideas",
            ));
        }
        Ok(Self { current, ideas })
    }
}

/// An idea that builds on itself through other ideas, if there is one.
fn in_a_circle(ideas: &[Idea]) -> Option<&str> {
    let builds_on: HashMap<&str, &[String]> = ideas
        .iter()
        .map(|idea| (idea.id.as_str(), idea.builds_on.as_slice()))
        .collect();
    // Peels off ideas whose prerequisites are all peeled off already; what's left sits in a circle.
    let mut done = HashSet::new();
    loop {
        let ready: Vec<&str> = ideas
            .iter()
            .map(|idea| idea.id.as_str())
            .filter(|id| !done.contains(id))
            .filter(|id| {
                builds_on[id]
                    .iter()
                    .all(|other| done.contains(other.as_str()))
            })
            .collect();
        if ready.is_empty() {
            break;
        }
        done.extend(ready);
    }
    ideas
        .iter()
        .map(|idea| idea.id.as_str())
        .find(|id| !done.contains(id))
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/graphs", get(list))
        .route("/projects/{id}/graph", put(replace))
}

#[derive(sqlx::FromRow)]
struct IdeaRow {
    project_id: String,
    id: String,
    title: String,
    icon: String,
    state: String,
}

/// Every project's graph, projects without ideas included.
async fn list(State(db): State<SqlitePool>) -> Result<Json<Vec<Graph>>, ApiError> {
    let projects: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT id, current_idea FROM projects ORDER BY name")
            .fetch_all(&db)
            .await?;
    let ideas: Vec<IdeaRow> = sqlx::query_as(
        "SELECT project_id, id, title, icon, state FROM ideas ORDER BY project_id, position",
    )
    .fetch_all(&db)
    .await?;
    let links: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT project_id, idea_id, builds_on FROM idea_links ORDER BY project_id, rowid",
    )
    .fetch_all(&db)
    .await?;

    let mut builds_on: HashMap<(String, String), Vec<String>> = HashMap::new();
    for (project, idea, other) in links {
        builds_on.entry((project, idea)).or_default().push(other);
    }
    let mut by_project: HashMap<String, Vec<Idea>> = HashMap::new();
    for row in ideas {
        let links = builds_on
            .remove(&(row.project_id.clone(), row.id.clone()))
            .unwrap_or_default();
        by_project.entry(row.project_id).or_default().push(Idea {
            id: row.id,
            title: row.title,
            icon: row.icon,
            state: Some(row.state),
            builds_on: links,
        });
    }
    let graphs = projects
        .into_iter()
        .map(|(project_id, current)| Graph {
            fields: GraphInput {
                current,
                ideas: by_project.remove(&project_id).unwrap_or_default(),
            },
            project_id,
        })
        .collect();
    Ok(Json(graphs))
}

/// Replaces a project's graph. Ideas that stay keep what's known about them, ideas left out go,
/// and the links are the given ones.
async fn replace(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
    Json(input): Json<GraphInput>,
) -> Result<Json<Graph>, ApiError> {
    let graph = Graph {
        project_id: project,
        fields: input,
    };
    let mut tx = db.begin().await?;
    let graph = write(&mut tx, graph).await?;
    tx.commit().await?;
    Ok(Json(graph))
}

/// Writes `graph` over what its project has, inside the caller's transaction, and returns it as
/// stored. The import shares this.
pub(super) async fn write(db: &mut SqliteConnection, graph: Graph) -> Result<Graph, ApiError> {
    let project = graph.project_id;
    let fields = graph.fields.validated()?;
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM projects WHERE id = ?1")
        .bind(&project)
        .fetch_optional(&mut *db)
        .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound);
    }

    // Links first, so removing an idea doesn't trip over a link that's about to go anyway.
    sqlx::query("DELETE FROM idea_links WHERE project_id = ?1")
        .bind(&project)
        .execute(&mut *db)
        .await?;
    // Ideas that stay are updated in place, so whatever hangs on them later stays too.
    let mut keep = Vec::with_capacity(fields.ideas.len());
    let mut ideas = Vec::with_capacity(fields.ideas.len());
    for (position, idea) in fields.ideas.into_iter().enumerate() {
        let state: String = sqlx::query_scalar(
            "INSERT INTO ideas (project_id, id, title, icon, state, position)
             VALUES (?1, ?2, ?3, ?4, COALESCE(?5, 'new'), ?6)
             ON CONFLICT (project_id, id) DO UPDATE SET
                 title = excluded.title,
                 icon = excluded.icon,
                 state = COALESCE(?5, ideas.state),
                 position = excluded.position
             RETURNING state",
        )
        .bind(&project)
        .bind(&idea.id)
        .bind(&idea.title)
        .bind(&idea.icon)
        .bind(&idea.state)
        .bind(i64::try_from(position).unwrap_or(i64::MAX))
        .fetch_one(&mut *db)
        .await?;
        keep.push(idea.id.clone());
        ideas.push(Idea {
            state: Some(state),
            ..idea
        });
    }
    sqlx::query(
        "DELETE FROM ideas WHERE project_id = ?1 AND id NOT IN (SELECT value FROM json_each(?2))",
    )
    .bind(&project)
    .bind(sqlx::types::Json(&keep))
    .execute(&mut *db)
    .await?;
    for idea in &ideas {
        for other in &idea.builds_on {
            sqlx::query(
                "INSERT INTO idea_links (project_id, idea_id, builds_on) VALUES (?1, ?2, ?3)",
            )
            .bind(&project)
            .bind(&idea.id)
            .bind(other)
            .execute(&mut *db)
            .await?;
        }
    }
    sqlx::query("UPDATE projects SET current_idea = ?2 WHERE id = ?1")
        .bind(&project)
        .bind(&fields.current)
        .execute(&mut *db)
        .await?;

    Ok(Graph {
        project_id: project,
        fields: GraphInput {
            current: fields.current,
            ideas,
        },
    })
}
