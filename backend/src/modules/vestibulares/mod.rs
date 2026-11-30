mod controllers;
pub(crate) mod models;
pub(crate) mod repositories;
mod services;
pub(crate) use services::frequency_service::{study_priority, trend};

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

#[cfg(test)]
mod tests {
    use super::*;
    use super::{
        models::{CatalogImport, StudyFilters},
        services::frequency_service::{matches_question, summarize},
    };
    use std::path::Path;

    #[test]
    fn revisa_topicos_sem_mudar_o_total_nem_sobrescrever_edicoes_locais() {
        let repo = SqliteExamRepository::open(Path::new(":memory:")).unwrap();
        let mut catalog: Vec<CatalogImport> =
            serde_json::from_str(include_str!("../../../../database/catalogo.json")).unwrap();
        let mark = catalog[0]
            .papers
            .iter_mut()
            .find(|paper| paper.code == "2024-dia-2")
            .unwrap()
            .questions
            .iter_mut()
            .find(|question| question.number == 24)
            .unwrap();
        mark.topic = Some("Tema revisado no projeto".into());
        for entry in &catalog {
            repo.import(entry, true).unwrap();
        }
        let filters = StudyFilters {
            subject: Some("História".into()),
            ..Default::default()
        };
        let exam = || {
            repo.exams()
                .unwrap()
                .into_iter()
                .find(|e| e.slug == "fuvest")
                .unwrap()
        };
        let original = summarize(exam(), repo.papers("fuvest").unwrap(), &filters);

        assert_eq!(repo.revise_catalog_topics().unwrap(), 28);
        assert_eq!(repo.revise_catalog_topics().unwrap(), 0);

        let papers = repo.papers("fuvest").unwrap();
        let revised = summarize(exam(), repo.papers("fuvest").unwrap(), &filters);
        assert_eq!(revised.total, original.total);
        assert!(
            revised
                .topics
                .iter()
                .any(|topic| topic.name == "Tema revisado no projeto")
        );
        let republica = revised
            .topics
            .iter()
            .find(|topic| topic.name == "República Velha")
            .unwrap();
        assert_eq!(republica.count, 1);
        assert_eq!(republica.total, original.total);
        assert_eq!(republica.years, [2024]);
        let filtered = StudyFilters {
            topic: Some(republica.name.clone()),
            ..filters
        };
        let questions: Vec<_> = papers
            .iter()
            .flat_map(|paper| &paper.questions)
            .filter(|question| matches_question(question, &filtered))
            .collect();
        assert_eq!(questions.len(), republica.count);
        assert!(
            questions[0]
                .statement
                .contains("transição do Império para a República")
        );
    }
}
