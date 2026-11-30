mod controllers;
mod models;
pub(crate) mod repositories;
mod services;

use std::sync::Arc;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, patch, post},
};

use crate::modules::vestibulares::repositories::SqliteExamRepository;
use controllers::project_controller;
use repositories::SqliteProjectRepository;
use services::{archive_search::ArchiveSearch, paper_analysis::MAX_PAPER_BYTES};

#[derive(Clone)]
pub struct ProjectState {
    projects: Arc<SqliteProjectRepository>,
    catalog: Arc<SqliteExamRepository>,
    archives: Arc<ArchiveSearch>,
}

pub fn routes(
    projects: Arc<SqliteProjectRepository>,
    catalog: Arc<SqliteExamRepository>,
) -> Result<Router, reqwest::Error> {
    let archives = Arc::new(ArchiveSearch::new()?);
    Ok(Router::new()
        .route(
            "/projects",
            get(project_controller::list).post(project_controller::create),
        )
        .route(
            "/projects/{id}/exam",
            patch(project_controller::select_exam),
        )
        .route("/projects/{id}/uploads", get(project_controller::uploads))
        .route(
            "/projects/{id}/uploads",
            post(project_controller::upload)
                .layer(DefaultBodyLimit::max(MAX_PAPER_BYTES + 32 * 1024)),
        )
        .route(
            "/projects/{id}/uploads/{paper_id}/analysis",
            post(project_controller::reanalyze_upload),
        )
        .route(
            "/projects/{id}/official",
            get(project_controller::official_papers).post(project_controller::pull),
        )
        .route("/projects/{id}/sources", get(project_controller::search))
        .route(
            "/projects/{id}/official/recent",
            post(project_controller::pull_recent),
        )
        .route(
            "/projects/{id}/papers/{paper_id}/file",
            get(project_controller::download),
        )
        .with_state(ProjectState {
            projects,
            catalog,
            archives,
        }))
}
