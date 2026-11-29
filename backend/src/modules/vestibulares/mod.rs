mod controllers;
pub(crate) mod models;
pub(crate) mod repositories;
mod services;

use std::sync::Arc;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};

use controllers::exam_controller;
use repositories::SqliteExamRepository;

pub(crate) fn routes(repo: Arc<SqliteExamRepository>) -> Router {
    Router::new()
        .route("/exams", get(exam_controller::exams))
        .route(
            "/exams/import",
            post(exam_controller::import_exam).layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route("/exams/{slug}/study", get(exam_controller::study))
        .route("/exams/{slug}/questions", get(exam_controller::questions))
        .with_state(repo)
}
