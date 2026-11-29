use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};

use crate::modules::vestibulares::{
    models::{CatalogImport, Exam, QuestionResult, StudyFilters, StudyOverview},
    repositories::{SqliteExamRepository, validate_catalog},
    services::frequency_service,
};

pub struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "message": self.1 }))).into_response()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        eprintln!("Erro no SQLite: {error}");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível consultar o catálogo.",
        )
    }
}

pub async fn exams(
    State(repo): State<Arc<SqliteExamRepository>>,
) -> Result<Json<Vec<Exam>>, ApiError> {
    Ok(Json(repo.exams()?))
}

fn get_exam(repo: &SqliteExamRepository, slug: &str) -> Result<Exam, ApiError> {
    repo.exams()?
        .into_iter()
        .find(|exam| exam.slug == slug)
        .ok_or(ApiError(
            StatusCode::NOT_FOUND,
            "Vestibular não cadastrado.",
        ))
}

pub async fn study(
    State(repo): State<Arc<SqliteExamRepository>>,
    Path(slug): Path<String>,
    Query(filters): Query<StudyFilters>,
) -> Result<Json<StudyOverview>, ApiError> {
    let exam = get_exam(&repo, &slug)?;
    let filters = StudyFilters {
        topic: None,
        paper: None,
        ..filters
    };
    Ok(Json(frequency_service::summarize(
        exam,
        repo.papers(&slug)?,
        &filters,
    )))
}

pub async fn questions(
    State(repo): State<Arc<SqliteExamRepository>>,
    Path(slug): Path<String>,
    Query(filters): Query<StudyFilters>,
) -> Result<Response, ApiError> {
    get_exam(&repo, &slug)?;
    let papers = repo.papers(&slug)?;
    let questions: Vec<_> = papers
        .iter()
        .filter(|paper| {
            filters
                .paper
                .as_ref()
                .is_none_or(|code| paper.summary.code == *code)
                && filters
                    .phase
                    .as_ref()
                    .is_none_or(|phase| paper.summary.phase == *phase)
        })
        .flat_map(|paper| {
            paper
                .questions
                .iter()
                .filter(|question| frequency_service::matches_question(question, &filters))
                .map(|question| QuestionResult {
                    paper: &paper.summary,
                    question,
                })
        })
        .collect();
    Ok(Json(questions).into_response())
}

pub async fn import_exam(
    State(repo): State<Arc<SqliteExamRepository>>,
    payload: Result<Json<CatalogImport>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Json(data) = match payload {
        Ok(data) => data,
        Err(error) => {
            return (
                error.status(),
                Json(serde_json::json!({
                    "message": format!("Catálogo inválido: {}", error.body_text())
                })),
            )
                .into_response();
        }
    };
    if let Err(error) = validate_catalog(&data) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "message": error.to_string()
            })),
        )
            .into_response();
    }
    match repo.import(&data, true) {
        Ok(true) => (StatusCode::CREATED, Json(data.exam)).into_response(),
        Ok(false) => {
            ApiError(StatusCode::CONFLICT, "Este vestibular já está cadastrado.").into_response()
        }
        Err(error) => {
            eprintln!("Falha ao importar: {error}");
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Não foi possível importar o catálogo.",
            )
            .into_response()
        }
    }
}
