//! Each idea's inner map: the small steps the idea is made of, from what the learner already knows
//! up to the idea itself, which steps build on which, how well the learner holds each, and the
//! step they're on. The first lesson on an idea builds its map, and later lessons adjust it.

use std::collections::HashSet;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use super::{
    graphs::{ID_MAX, TITLE_MAX, checked_links, checked_state, in_a_circle},
    required,
};
use crate::error::ApiError;

/// More steps than one idea needs, few enough to show at once.
const STEPS_MAX: usize = 100;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Map {
    pub(super) project_id: String,
    pub(super) idea_id: String,
    #[serde(flatten)]
    fields: MapInput,
}

/// What a client sends to replace an idea's map.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MapInput {
    /// The step the learner is on now.
    #[serde(default)]
    current: Option<String>,
    /// In the order they're taught.
    steps: Vec<Step>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    id: String,
    title: String,
    /// `new`, `fading` or `solid`, judged from the learner's answers. Left out of a write, a step
    /// keeps what was known about it, and a new step starts as `new`.
    #[serde(default)]
    state: Option<String>,
    /// The steps in the same map this one builds on.
    #[serde(default)]
    builds_on: Vec<String>,
}

impl MapInput {
    /// Trims every field and rejects a map the app couldn't show, like a graph.
    fn validated(self) -> Result<Self, ApiError> {
        if self.steps.len() > STEPS_MAX {
            return Err(ApiError::invalid(format!(
                "a map takes at most {STEPS_MAX} steps"
            )));
        }
        let mut ids = HashSet::new();
        let mut steps = Vec::with_capacity(self.steps.len());
        for step in self.steps {
            let id = required("step id", &step.id, ID_MAX)?;
            if !ids.insert(id.clone()) {
                return Err(ApiError::invalid(format!(
                    "the step id {id} is there twice"
                )));
            }
            steps.push(Step {
                title: required("step title", &step.title, TITLE_MAX)?,
                state: checked_state("step", step.state)?,
                builds_on: step.builds_on,
                id,
            });
        }
        for step in &mut steps {
            step.builds_on = checked_links(("step", "map"), &step.id, &step.builds_on, &ids)?;
        }
        let links: Vec<(&str, &[String])> = steps
            .iter()
            .map(|step| (step.id.as_str(), step.builds_on.as_slice()))
            .collect();
        if let Some(step) = in_a_circle(&links) {
            return Err(ApiError::invalid(format!(
                "the step {step} ends up building on itself"
            )));
        }
        let current = self
            .current
            .map(|id| required("current", &id, ID_MAX))
            .transpose()?;
        if current.as_ref().is_some_and(|id| !ids.contains(id)) {
            return Err(ApiError::invalid("current must be one of the map's steps"));
        }
        Ok(Self { current, steps })
    }
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/projects/{id}/maps", get(list))
        .route("/projects/{id}/ideas/{idea}/map", get(read).put(replace))
}

#[derive(sqlx::FromRow)]
struct StepRow {
    idea_id: String,
    id: String,
    title: String,
    state: String,
}

/// The maps of a project's ideas that have one.
async fn list(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
) -> Result<Json<Vec<Map>>, ApiError> {
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM projects WHERE id = ?1")
        .bind(&project)
        .fetch_optional(&db)
        .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound);
    }
    let maps = load(&db, &project, None).await?;
    Ok(Json(
        maps.into_iter()
            .filter(|map| !map.fields.steps.is_empty())
            .collect(),
    ))
}

/// One idea's map; empty while it has none.
async fn read(
    State(db): State<SqlitePool>,
    Path((project, idea)): Path<(String, String)>,
) -> Result<Json<Map>, ApiError> {
    load(&db, &project, Some(&idea))
        .await?
        .pop()
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// The maps of every idea in `project`, or of `idea` only.
async fn load(db: &SqlitePool, project: &str, idea: Option<&str>) -> Result<Vec<Map>, ApiError> {
    let ideas: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT id, current_step FROM ideas
         WHERE project_id = ?1 AND (?2 IS NULL OR id = ?2) ORDER BY position",
    )
    .bind(project)
    .bind(idea)
    .fetch_all(db)
    .await?;
    let steps: Vec<StepRow> = sqlx::query_as(
        "SELECT idea_id, id, title, state FROM idea_steps
         WHERE project_id = ?1 AND (?2 IS NULL OR idea_id = ?2) ORDER BY idea_id, position",
    )
    .bind(project)
    .bind(idea)
    .fetch_all(db)
    .await?;
    let links: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT idea_id, step_id, builds_on FROM step_links
         WHERE project_id = ?1 AND (?2 IS NULL OR idea_id = ?2) ORDER BY rowid",
    )
    .bind(project)
    .bind(idea)
    .fetch_all(db)
    .await?;
    Ok(ideas
        .into_iter()
        .map(|(idea, current)| {
            let steps = steps
                .iter()
                .filter(|step| step.idea_id == idea)
                .map(|step| Step {
                    id: step.id.clone(),
                    title: step.title.clone(),
                    state: Some(step.state.clone()),
                    builds_on: links
                        .iter()
                        .filter(|(of, from, _)| *of == idea && *from == step.id)
                        .map(|(_, _, other)| other.clone())
                        .collect(),
                })
                .collect();
            Map {
                project_id: project.to_owned(),
                idea_id: idea,
                fields: MapInput { current, steps },
            }
        })
        .collect())
}

/// Replaces an idea's map. Steps that stay keep what's known about them and steps left out go.
async fn replace(
    State(db): State<SqlitePool>,
    Path((project, idea)): Path<(String, String)>,
    Json(input): Json<MapInput>,
) -> Result<Json<Map>, ApiError> {
    let map = Map {
        project_id: project,
        idea_id: idea,
        fields: input,
    };
    let mut tx = db.begin().await?;
    let map = write(&mut tx, map).await?;
    tx.commit().await?;
    Ok(Json(map))
}

/// Writes `map` over what its idea has, inside the caller's transaction, and returns it as stored.
/// The import shares this.
pub(super) async fn write(db: &mut SqliteConnection, map: Map) -> Result<Map, ApiError> {
    let (project, idea) = (map.project_id, map.idea_id);
    let fields = map.fields.validated()?;
    let exists: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM ideas WHERE project_id = ?1 AND id = ?2")
            .bind(&project)
            .bind(&idea)
            .fetch_optional(&mut *db)
            .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound);
    }

    sqlx::query("DELETE FROM step_links WHERE project_id = ?1 AND idea_id = ?2")
        .bind(&project)
        .bind(&idea)
        .execute(&mut *db)
        .await?;
    let mut keep = Vec::with_capacity(fields.steps.len());
    let mut steps = Vec::with_capacity(fields.steps.len());
    for (position, step) in fields.steps.into_iter().enumerate() {
        let state: String = sqlx::query_scalar(
            "INSERT INTO idea_steps (project_id, idea_id, id, title, state, position)
             VALUES (?1, ?2, ?3, ?4, COALESCE(?5, 'new'), ?6)
             ON CONFLICT (project_id, idea_id, id) DO UPDATE SET
                 title = excluded.title,
                 state = COALESCE(?5, idea_steps.state),
                 position = excluded.position
             RETURNING state",
        )
        .bind(&project)
        .bind(&idea)
        .bind(&step.id)
        .bind(&step.title)
        .bind(&step.state)
        .bind(i64::try_from(position).unwrap_or(i64::MAX))
        .fetch_one(&mut *db)
        .await?;
        keep.push(step.id.clone());
        steps.push(Step {
            state: Some(state),
            ..step
        });
    }
    sqlx::query(
        "DELETE FROM idea_steps WHERE project_id = ?1 AND idea_id = ?2
         AND id NOT IN (SELECT value FROM json_each(?3))",
    )
    .bind(&project)
    .bind(&idea)
    .bind(sqlx::types::Json(&keep))
    .execute(&mut *db)
    .await?;
    for step in &steps {
        for other in &step.builds_on {
            sqlx::query(
                "INSERT INTO step_links (project_id, idea_id, step_id, builds_on)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .bind(&project)
            .bind(&idea)
            .bind(&step.id)
            .bind(other)
            .execute(&mut *db)
            .await?;
        }
    }
    sqlx::query("UPDATE ideas SET current_step = ?3 WHERE project_id = ?1 AND id = ?2")
        .bind(&project)
        .bind(&idea)
        .bind(&fields.current)
        .execute(&mut *db)
        .await?;

    Ok(Map {
        project_id: project,
        idea_id: idea,
        fields: MapInput {
            current: fields.current,
            steps,
        },
    })
}
