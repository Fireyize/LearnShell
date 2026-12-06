//! Projects: one thing being learned, in a category, with an optional exam.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::{SqliteExecutor, SqlitePool};

use super::{new_id, optional, required};
use crate::error::{ApiError, is_foreign_key_violation};

const NAME_MAX: usize = 100;
const ICON_MAX: usize = 64;
const TEXT_MAX: usize = 500;
/// The project columns, as a macro so every query stays a fixed string.
macro_rules! columns {
    () => {
        "id, category_id, name, icon, color, goal, \
         exam_date, exam_professor, exam_place, exam_format, exam_allowed"
    };
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Project {
    pub(super) id: String,
    #[serde(flatten)]
    pub(super) fields: ProjectInput,
}

/// What a client sends to create or replace a project.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProjectInput {
    pub(super) category_id: String,
    name: String,
    /// An icon name the app knows, for example `brain`.
    icon: String,
    /// `#rrggbb`. Marks the project in the sidebar and the calendar.
    color: String,
    goal: String,
    exam: Option<Exam>,
}

/// What the learner needs to know about an exam; the format decides how to prepare.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Exam {
    date: NaiveDate,
    #[serde(default)]
    professor: String,
    #[serde(default)]
    place: String,
    #[serde(default)]
    format: String,
    #[serde(default)]
    allowed: String,
}

#[derive(sqlx::FromRow)]
struct ProjectRow {
    id: String,
    category_id: String,
    name: String,
    icon: String,
    color: String,
    goal: String,
    exam_date: Option<NaiveDate>,
    exam_professor: String,
    exam_place: String,
    exam_format: String,
    exam_allowed: String,
}

impl From<ProjectRow> for Project {
    fn from(row: ProjectRow) -> Self {
        let exam = row.exam_date.map(|date| Exam {
            date,
            professor: row.exam_professor,
            place: row.exam_place,
            format: row.exam_format,
            allowed: row.exam_allowed,
        });
        Self {
            id: row.id,
            fields: ProjectInput {
                category_id: row.category_id,
                name: row.name,
                icon: row.icon,
                color: row.color,
                goal: row.goal,
                exam,
            },
        }
    }
}

impl ProjectInput {
    /// Trims every field and rejects what the app couldn't show.
    pub(super) fn validated(self) -> Result<Self, ApiError> {
        let color = self.color.trim().to_ascii_lowercase();
        let is_hex = color.len() == 7
            && color.starts_with('#')
            && color[1..].chars().all(|c| c.is_ascii_hexdigit());
        if !is_hex {
            return Err(ApiError::invalid("color must look like #60a5fa"));
        }
        let exam = self
            .exam
            .map(|exam| {
                Ok::<_, ApiError>(Exam {
                    date: exam.date,
                    professor: optional("exam professor", &exam.professor, TEXT_MAX)?,
                    place: optional("exam place", &exam.place, TEXT_MAX)?,
                    format: optional("exam format", &exam.format, TEXT_MAX)?,
                    allowed: optional("exam allowed", &exam.allowed, TEXT_MAX)?,
                })
            })
            .transpose()?;
        Ok(Self {
            category_id: required("categoryId", &self.category_id, NAME_MAX)?,
            name: required("name", &self.name, NAME_MAX)?,
            icon: required("icon", &self.icon, ICON_MAX)?,
            color,
            goal: optional("goal", &self.goal, TEXT_MAX)?,
            exam,
        })
    }
}

pub fn router() -> Router<SqlitePool> {
    Router::new()
        .route("/projects", get(list).post(create))
        .route("/projects/{id}", get(read).put(update).delete(remove))
}

async fn list(State(db): State<SqlitePool>) -> Result<Json<Vec<Project>>, ApiError> {
    let rows: Vec<ProjectRow> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM projects ORDER BY name"
    ))
    .fetch_all(&db)
    .await?;
    Ok(Json(rows.into_iter().map(Project::from).collect()))
}

async fn read(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<Json<Project>, ApiError> {
    let row: Option<ProjectRow> = sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM projects WHERE id = ?1"
    ))
    .bind(id)
    .fetch_optional(&db)
    .await?;
    row.map(|row| Json(row.into())).ok_or(ApiError::NotFound)
}

async fn create(
    State(db): State<SqlitePool>,
    Json(input): Json<ProjectInput>,
) -> Result<(StatusCode, Json<Project>), ApiError> {
    let project = write(&db, INSERT, new_id(), input.validated()?)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok((StatusCode::CREATED, Json(project)))
}

async fn update(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
    Json(input): Json<ProjectInput>,
) -> Result<Json<Project>, ApiError> {
    let sql = concat!(
        "UPDATE projects SET category_id = ?2, name = ?3, icon = ?4, color = ?5, goal = ?6, exam_date = ?7, \
         exam_professor = ?8, exam_place = ?9, exam_format = ?10, exam_allowed = ?11 \
         WHERE id = ?1 RETURNING ",
        columns!()
    );
    write(&db, sql, id, input.validated()?)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// The insert that `create` and the import share.
pub(super) const INSERT: &str = concat!(
    "INSERT INTO projects (",
    columns!(),
    ") VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) RETURNING ",
    columns!()
);

/// Runs an insert or update whose eleven parameters are the id and the project's columns in order.
pub(super) async fn write<'c>(
    db: impl SqliteExecutor<'c>,
    sql: &'static str,
    id: String,
    input: ProjectInput,
) -> Result<Option<Project>, ApiError> {
    let (date, professor, place, format, allowed) = match input.exam {
        Some(exam) => (
            Some(exam.date),
            exam.professor,
            exam.place,
            exam.format,
            exam.allowed,
        ),
        None => Default::default(),
    };
    let row: Option<ProjectRow> = sqlx::query_as(sql)
        .bind(id)
        .bind(input.category_id)
        .bind(input.name)
        .bind(input.icon)
        .bind(input.color)
        .bind(input.goal)
        .bind(date)
        .bind(professor)
        .bind(place)
        .bind(format)
        .bind(allowed)
        .fetch_optional(db)
        .await
        .map_err(|error| {
            if is_foreign_key_violation(&error) {
                ApiError::invalid("categoryId doesn't name a category")
            } else {
                error.into()
            }
        })?;
    Ok(row.map(Project::from))
}

async fn remove(
    State(db): State<SqlitePool>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let result = sqlx::query("DELETE FROM projects WHERE id = ?1")
        .bind(id)
        .execute(&db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
