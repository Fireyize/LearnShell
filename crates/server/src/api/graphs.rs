//! Each project's idea graph: the ideas it's made of, which ideas build on which, the sources and
//! practice exam questions each idea's lessons teach from, and the idea the learner is working on
//! now.

use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use super::{optional, required};
use crate::error::ApiError;

pub(super) const ID_MAX: usize = 100;
pub(super) const TITLE_MAX: usize = 200;
const ICON_MAX: usize = 64;
/// More ideas than a course has, few enough to check in one go.
const IDEAS_MAX: usize = 1_000;
const STATES: [&str; 3] = ["new", "fading", "solid"];
const FORMAT_MAX: usize = 200;
/// A long question with its answers fits.
const QUESTION_MAX: usize = 20_000;
/// More than one idea is asked about, even across several practice exams.
const QUESTIONS_MAX: usize = 200;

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
    /// The ids of the project's sources the idea was built from, which its lessons teach from.
    #[serde(default)]
    sources: Vec<String>,
    /// Questions on this idea from practice exams.
    #[serde(default)]
    questions: Vec<Question>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Question {
    /// The id of the source it came from, if it's one of the project's sources.
    #[serde(default)]
    source: Option<String>,
    /// How it's asked, in the exam's words: "multiple choice, one right answer".
    format: String,
    text: String,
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
            let state = checked_state("idea", idea.state)?;
            if idea.questions.len() > QUESTIONS_MAX {
                return Err(ApiError::invalid(format!(
                    "an idea takes at most {QUESTIONS_MAX} questions"
                )));
            }
            let mut sources = Vec::new();
            for source in idea.sources {
                let source = required("idea source", &source, ID_MAX)?;
                if !sources.contains(&source) {
                    sources.push(source);
                }
            }
            let questions = idea
                .questions
                .into_iter()
                .map(|question| {
                    Ok(Question {
                        source: question
                            .source
                            .map(|source| optional("question source", &source, ID_MAX))
                            .transpose()?
                            .filter(|source| !source.is_empty()),
                        format: required("question format", &question.format, FORMAT_MAX)?,
                        text: required("question text", &question.text, QUESTION_MAX)?,
                    })
                })
                .collect::<Result<_, ApiError>>()?;
            ideas.push(Idea {
                id,
                title: required("idea title", &idea.title, TITLE_MAX)?,
                icon: required("idea icon", &idea.icon, ICON_MAX)?,
                state,
                builds_on: idea.builds_on,
                sources,
                questions,
            });
        }
        for idea in &mut ideas {
            idea.builds_on = checked_links(("idea", "graph"), &idea.id, &idea.builds_on, &ids)?;
        }
        let links: Vec<(&str, &[String])> = ideas
            .iter()
            .map(|idea| (idea.id.as_str(), idea.builds_on.as_slice()))
            .collect();
        if let Some(idea) = in_a_circle(&links) {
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

/// A state given for an idea or a step: `new`, `fading` or `solid`, or `None` to keep what's known.
pub(super) fn checked_state(what: &str, state: Option<String>) -> Result<Option<String>, ApiError> {
    state
        .map(|state| {
            let state = optional(&format!("{what} state"), &state, ID_MAX)?;
            if STATES.contains(&state.as_str()) {
                Ok(state)
            } else {
                Err(ApiError::invalid(format!(
                    "{what} state must be new, fading or solid"
                )))
            }
        })
        .transpose()
}

/// What `id` builds on, trimmed and without doubles. Refuses `id` itself and anything that isn't
/// one of `ids`. The first pair names a node and the whole, like ("idea", "graph").
pub(super) fn checked_links(
    (what, whole): (&str, &str),
    id: &str,
    builds_on: &[String],
    ids: &HashSet<String>,
) -> Result<Vec<String>, ApiError> {
    let mut kept: Vec<String> = Vec::new();
    for other in builds_on {
        let other = other.trim();
        if other == id {
            return Err(ApiError::invalid(format!(
                "the {what} {id} can't build on itself"
            )));
        }
        if !ids.contains(other) {
            return Err(ApiError::invalid(format!(
                "the {what} {id} builds on {other}, which isn't in the {whole}"
            )));
        }
        if !kept.iter().any(|known| known == other) {
            kept.push(other.to_owned());
        }
    }
    Ok(kept)
}

/// A node that builds on itself through others, if there is one. Each node comes with what it
/// builds on.
pub(super) fn in_a_circle<'a>(nodes: &[(&'a str, &'a [String])]) -> Option<&'a str> {
    let builds_on: HashMap<&str, &[String]> = nodes.iter().copied().collect();
    // Peels off nodes whose prerequisites are all peeled off already; what's left sits in a circle.
    let mut done = HashSet::new();
    loop {
        let ready: Vec<&str> = nodes
            .iter()
            .map(|(id, _)| *id)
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
    nodes
        .iter()
        .map(|(id, _)| *id)
        .find(|id| !done.contains(id))
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/graphs", get(list))
        .route("/projects/{id}/graph", get(read).put(replace))
}

#[derive(sqlx::FromRow)]
struct IdeaRow {
    project_id: String,
    id: String,
    title: String,
    icon: String,
    state: String,
}

#[derive(sqlx::FromRow)]
struct QuestionRow {
    project_id: String,
    idea_id: String,
    #[sqlx(flatten)]
    question: Question,
}

/// Every project's graph, projects without ideas included.
async fn list(State(db): State<SqlitePool>) -> Result<Json<Vec<Graph>>, ApiError> {
    Ok(Json(load(&db, None).await?))
}

/// One project's graph.
async fn read(
    State(db): State<SqlitePool>,
    Path(project): Path<String>,
) -> Result<Json<Graph>, ApiError> {
    load(&db, Some(&project))
        .await?
        .pop()
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// The graphs of every project, or of `project` only.
async fn load(db: &SqlitePool, project: Option<&str>) -> Result<Vec<Graph>, ApiError> {
    let projects: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT id, current_idea FROM projects WHERE ?1 IS NULL OR id = ?1 ORDER BY name",
    )
    .bind(project)
    .fetch_all(db)
    .await?;
    let ideas: Vec<IdeaRow> = sqlx::query_as(
        "SELECT project_id, id, title, icon, state FROM ideas
         WHERE ?1 IS NULL OR project_id = ?1 ORDER BY project_id, position",
    )
    .bind(project)
    .fetch_all(db)
    .await?;
    let links: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT project_id, idea_id, builds_on FROM idea_links
         WHERE ?1 IS NULL OR project_id = ?1 ORDER BY project_id, rowid",
    )
    .bind(project)
    .fetch_all(db)
    .await?;
    let sources: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT project_id, idea_id, source_id FROM idea_sources
         WHERE ?1 IS NULL OR project_id = ?1 ORDER BY project_id, idea_id, position",
    )
    .bind(project)
    .fetch_all(db)
    .await?;
    let questions: Vec<QuestionRow> = sqlx::query_as(
        "SELECT project_id, idea_id, source_id AS source, format, text FROM idea_questions
         WHERE ?1 IS NULL OR project_id = ?1 ORDER BY project_id, idea_id, position",
    )
    .bind(project)
    .fetch_all(db)
    .await?;

    let mut builds_on: HashMap<(String, String), Vec<String>> = HashMap::new();
    for (project, idea, other) in links {
        builds_on.entry((project, idea)).or_default().push(other);
    }
    let mut sources_of: HashMap<(String, String), Vec<String>> = HashMap::new();
    for (project, idea, source) in sources {
        sources_of.entry((project, idea)).or_default().push(source);
    }
    let mut questions_on: HashMap<(String, String), Vec<Question>> = HashMap::new();
    for row in questions {
        questions_on
            .entry((row.project_id, row.idea_id))
            .or_default()
            .push(row.question);
    }
    let mut by_project: HashMap<String, Vec<Idea>> = HashMap::new();
    for row in ideas {
        let key = (row.project_id.clone(), row.id.clone());
        by_project.entry(row.project_id).or_default().push(Idea {
            id: row.id,
            title: row.title,
            icon: row.icon,
            state: Some(row.state),
            builds_on: builds_on.remove(&key).unwrap_or_default(),
            sources: sources_of.remove(&key).unwrap_or_default(),
            questions: questions_on.remove(&key).unwrap_or_default(),
        });
    }
    Ok(projects
        .into_iter()
        .map(|(project_id, current)| Graph {
            fields: GraphInput {
                current,
                ideas: by_project.remove(&project_id).unwrap_or_default(),
            },
            project_id,
        })
        .collect())
}

/// Replaces a project's graph. Ideas that stay keep what's known about them, ideas left out go,
/// and the links, sources and questions are the given ones.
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
    names_own_sources(db, &project, &fields.ideas).await?;

    // Links first, so removing an idea doesn't trip over a link that's about to go anyway.
    for delete in [
        "DELETE FROM idea_links WHERE project_id = ?1",
        "DELETE FROM idea_sources WHERE project_id = ?1",
        "DELETE FROM idea_questions WHERE project_id = ?1",
    ] {
        sqlx::query(delete).bind(&project).execute(&mut *db).await?;
    }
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
        write_material(db, &project, idea).await?;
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

/// Checks that every source the ideas name is one of the project's own.
async fn names_own_sources(
    db: &mut SqliteConnection,
    project: &str,
    ideas: &[Idea],
) -> Result<(), ApiError> {
    let known: HashSet<String> = sqlx::query_scalar("SELECT id FROM sources WHERE project_id = ?1")
        .bind(project)
        .fetch_all(&mut *db)
        .await?
        .into_iter()
        .collect();
    for idea in ideas {
        let mut named = idea.sources.iter().chain(
            idea.questions
                .iter()
                .filter_map(|question| question.source.as_ref()),
        );
        if let Some(source) = named.find(|source| !known.contains(*source)) {
            return Err(ApiError::invalid(format!(
                "the idea {} names the source {source}, which isn't in the project",
                idea.id
            )));
        }
    }
    Ok(())
}

/// Stores the sources an idea was built from and its questions, in their order.
async fn write_material(
    db: &mut SqliteConnection,
    project: &str,
    idea: &Idea,
) -> Result<(), ApiError> {
    for (position, source) in idea.sources.iter().enumerate() {
        sqlx::query(
            "INSERT INTO idea_sources (project_id, idea_id, source_id, position)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(project)
        .bind(&idea.id)
        .bind(source)
        .bind(i64::try_from(position).unwrap_or(i64::MAX))
        .execute(&mut *db)
        .await?;
    }
    for (position, question) in idea.questions.iter().enumerate() {
        sqlx::query(
            "INSERT INTO idea_questions (project_id, idea_id, position, source_id, format, text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(project)
        .bind(&idea.id)
        .bind(i64::try_from(position).unwrap_or(i64::MAX))
        .bind(&question.source)
        .bind(&question.format)
        .bind(&question.text)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}
