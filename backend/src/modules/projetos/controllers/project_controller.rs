use std::sync::Arc;

use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use super::super::{
    ProjectState,
    models::{
        ExamSelection, NewPaper, NewProject, OfficialCandidate, PaperFilters, PaperOrigin,
        PaperReport, Project, QuestionAnalysis,
    },
    services::{
        archive_search::{OfficialSearch, recent_candidates},
        paper_analysis::{analyze, analyze_with_catalog, summarize, verified_catalog_entry},
    },
};
use crate::modules::vestibulares::models::{Exam, RecordedPaper};

pub struct ProjectError(StatusCode, String);

impl ProjectError {
    fn bad(message: impl Into<String>) -> Self {
        Self(StatusCode::BAD_REQUEST, message.into())
    }
    fn missing(message: &str) -> Self {
        Self(StatusCode::NOT_FOUND, message.to_owned())
    }
}

impl IntoResponse for ProjectError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "message": self.1 }))).into_response()
    }
}

impl From<rusqlite::Error> for ProjectError {
    fn from(error: rusqlite::Error) -> Self {
        eprintln!("Erro no SQLite dos projetos: {error}");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Não foi possível acessar o projeto.".to_owned(),
        )
    }
}

pub async fn list(State(state): State<ProjectState>) -> Result<Json<Vec<Project>>, ProjectError> {
    Ok(Json(state.projects.list()?))
}

pub async fn create(
    State(state): State<ProjectState>,
    Json(input): Json<NewProject>,
) -> Result<(StatusCode, Json<Project>), ProjectError> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(ProjectError::bad("Informe um nome de até 100 caracteres."));
    }
    Ok((StatusCode::CREATED, Json(state.projects.create(name)?)))
}

pub async fn select_exam(
    State(state): State<ProjectState>,
    Path(id): Path<i64>,
    Json(input): Json<ExamSelection>,
) -> Result<Json<Project>, ProjectError> {
    if !state
        .catalog
        .exams()?
        .into_iter()
        .any(|exam| exam.slug == input.exam_slug)
    {
        return Err(ProjectError::missing("A banca ainda não está no catálogo."));
    }
    state
        .projects
        .select_exam(id, &input.exam_slug)?
        .map(Json)
        .ok_or_else(|| ProjectError::missing("Projeto não encontrado."))
}

fn project(state: &ProjectState, id: i64) -> Result<Project, ProjectError> {
    state
        .projects
        .get(id)?
        .ok_or_else(|| ProjectError::missing("Projeto não encontrado."))
}

fn official_catalog(
    state: &ProjectState,
    project: &Project,
) -> Result<(Exam, Vec<RecordedPaper>), ProjectError> {
    let slug = project
        .exam_slug
        .as_deref()
        .ok_or_else(|| ProjectError::bad("Escolha uma banca."))?;
    let exam = state
        .catalog
        .exams()?
        .into_iter()
        .find(|exam| exam.slug == slug)
        .ok_or_else(|| ProjectError::missing("A banca ainda não está no catálogo."))?;
    Ok((exam, state.catalog.papers(slug)?))
}

fn report(
    state: &ProjectState,
    id: i64,
    origin: PaperOrigin,
) -> Result<Json<PaperReport>, ProjectError> {
    Ok(Json(summarize(
        state.projects.papers(id, origin)?,
        &PaperFilters::default(),
    )))
}

pub async fn uploads(
    State(state): State<ProjectState>,
    Path(id): Path<i64>,
    Query(filters): Query<PaperFilters>,
) -> Result<Json<PaperReport>, ProjectError> {
    project(&state, id)?;
    Ok(Json(summarize(
        state.projects.papers(id, PaperOrigin::Uploaded)?,
        &filters,
    )))
}

pub async fn official_papers(
    State(state): State<ProjectState>,
    Path(id): Path<i64>,
) -> Result<Json<PaperReport>, ProjectError> {
    project(&state, id)?;
    report(&state, id, PaperOrigin::Official)
}

fn paper_metadata(year: Option<i32>, phase: Option<String>) -> Result<(i32, String), ProjectError> {
    let year = year
        .filter(|year| (1900..=2200).contains(year))
        .ok_or_else(|| ProjectError::bad("Informe o ano da prova."))?;
    let phase = phase
        .map(|phase| phase.trim().to_owned())
        .filter(|phase| !phase.is_empty() && phase.chars().count() <= 60)
        .ok_or_else(|| ProjectError::bad("Informe a fase da prova."))?;
    Ok((year, phase))
}

pub async fn upload(
    State(state): State<ProjectState>,
    Path(id): Path<i64>,
    mut fields: Multipart,
) -> Result<(StatusCode, Json<PaperReport>), ProjectError> {
    let project = project(&state, id)?;
    let mut file = None;
    let mut year = None;
    let mut phase = None;
    while let Some(field) = fields.next_field().await.map_err(|err| {
        ProjectError(
            err.status(),
            "Não foi possível ler o envio. O limite é de 12 MB.".to_owned(),
        )
    })? {
        match field.name() {
            Some("file") if file.is_none() => {
                let name = field
                    .file_name()
                    .unwrap_or("Prova")
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("Prova")
                    .chars()
                    .take(160)
                    .collect::<String>();
                let bytes = field.bytes().await.map_err(|err| {
                    ProjectError(
                        err.status(),
                        "Não foi possível ler o arquivo. O limite é de 12 MB.".to_owned(),
                    )
                })?;
                file = Some((name, bytes.to_vec()));
            }
            Some("year") => {
                year = field.text().await.ok().and_then(|value| value.parse().ok());
            }
            Some("phase") => {
                phase = field.text().await.ok();
            }
            _ => {}
        }
    }
    let (title, bytes) =
        file.ok_or_else(|| ProjectError::bad("Selecione uma prova para enviar."))?;
    let (year, phase) = paper_metadata(year, phase)?;
    let origin = PaperOrigin::Uploaded;
    let catalog = Arc::clone(&state.catalog);
    let paper = tokio::task::spawn_blocking(move || {
        let (format, questions) =
            analyze_uploaded(&catalog, project.exam_slug.as_deref(), &bytes, &title)?;
        Ok::<_, ProjectError>(NewPaper {
            origin,
            exam_slug: None,
            source_url: None,
            title,
            year,
            phase,
            format,
            bytes,
            questions,
        })
    })
    .await
    .map_err(|_| ProjectError::bad("Não foi possível analisar o arquivo."))??;
    save(&state, id, &paper)
}

fn analyze_uploaded(
    catalog: &crate::modules::vestibulares::repositories::SqliteExamRepository,
    exam_slug: Option<&str>,
    bytes: &[u8],
    title: &str,
) -> Result<(String, Vec<QuestionAnalysis>), ProjectError> {
    let verified = verified_catalog_entry(bytes);
    let slug = verified.map(|(slug, _)| slug).or(exam_slug);
    let references = slug
        .map(|slug| catalog.papers(slug))
        .transpose()?
        .unwrap_or_default();
    let matched =
        verified.and_then(|(_, code)| references.iter().find(|paper| paper.summary.code == code));
    analyze_with_catalog(bytes, title, &references, matched).map_err(ProjectError::bad)
}

pub async fn reanalyze_upload(
    State(state): State<ProjectState>,
    Path((id, paper_id)): Path<(i64, i64)>,
) -> Result<Json<PaperReport>, ProjectError> {
    let project = project(&state, id)?;
    let (title, bytes, previous) = state
        .projects
        .uploaded_source(id, paper_id)?
        .ok_or_else(|| ProjectError::missing("Arquivo enviado não encontrado neste projeto."))?;
    let catalog = Arc::clone(&state.catalog);
    let (_, questions) = tokio::task::spawn_blocking(move || {
        analyze_uploaded(&catalog, project.exam_slug.as_deref(), &bytes, &title)
    })
    .await
    .map_err(|_| ProjectError::bad("Não foi possível analisar o arquivo."))??;
    if questions.is_empty() && previous != "[]" {
        return Err(ProjectError::bad(
            "Nenhuma questão foi encontrada na nova análise. A análise anterior foi preservada.",
        ));
    }
    if !state
        .projects
        .update_uploaded_analysis(id, paper_id, &previous, &questions)?
    {
        return Err(ProjectError(
            StatusCode::CONFLICT,
            "O resultado foi alterado em outra análise. Tente novamente.".into(),
        ));
    }
    report(&state, id, PaperOrigin::Uploaded)
}

#[derive(Deserialize)]
pub struct SearchInput {
    #[serde(default)]
    q: String,
}

pub async fn search(
    State(state): State<ProjectState>,
    Path(id): Path<i64>,
    Query(input): Query<SearchInput>,
) -> Result<Json<OfficialSearch>, ProjectError> {
    let project = project(&state, id)?;
    let (exam, papers) = official_catalog(&state, &project)?;
    let query: String = input.q.chars().take(100).collect();
    Ok(Json(state.archives.find(&exam, &papers, &query).await))
}

#[derive(Deserialize)]
pub struct PullInput {
    exam_slug: String,
    url: String,
    year: Option<i32>,
    phase: Option<String>,
}

pub async fn pull(
    State(state): State<ProjectState>,
    Path(id): Path<i64>,
    Json(input): Json<PullInput>,
) -> Result<(StatusCode, Json<PaperReport>), ProjectError> {
    let project = project(&state, id)?;
    let (exam, references) = official_catalog(&state, &project)?;
    if exam.slug != input.exam_slug {
        return Err(ProjectError::bad(
            "A banca ativa mudou. Faça a busca de novo.",
        ));
    }

    let search = state.archives.find(&exam, &references, "").await;
    let candidate = search
        .results
        .into_iter()
        .find(|candidate| candidate.url == input.url)
        .ok_or_else(|| ProjectError::bad("O caderno não foi encontrado no acervo desta banca."))?;
    let (year, phase) = paper_metadata(
        candidate.year.or(input.year),
        candidate.phase.clone().or(input.phase),
    )?;
    let paper = download_and_analyze(
        &state,
        exam.slug,
        Arc::new(references),
        candidate,
        year,
        phase,
    )
    .await?;
    save(&state, id, &paper)
}

async fn download_and_analyze(
    state: &ProjectState,
    slug: String,
    references: Arc<Vec<RecordedPaper>>,
    candidate: OfficialCandidate,
    year: i32,
    phase: String,
) -> Result<NewPaper, ProjectError> {
    let bytes = state
        .archives
        .fetch_paper(&candidate)
        .await
        .map_err(|message| ProjectError(StatusCode::BAD_GATEWAY, message))?;
    let title = candidate.title.chars().take(160).collect::<String>();
    let origin = PaperOrigin::Official;
    tokio::task::spawn_blocking(move || {
        let (format, extracted) = analyze(&bytes, "prova.pdf", &references)?;
        let questions = references
            .iter()
            .find(|paper| {
                paper.summary.source_url.split('#').next() == Some(candidate.url.as_str())
            })
            .map_or(extracted, |paper| {
                paper
                    .questions
                    .iter()
                    .map(|question| QuestionAnalysis {
                        label: question
                            .label
                            .clone()
                            .unwrap_or_else(|| format!("{:02}", question.number)),
                        page: question.page,
                        statement: question.statement.clone(),
                        subject: Some(question.subject.clone()),
                        topic: question.topic.clone(),
                    })
                    .collect()
            });
        Ok::<_, String>(NewPaper {
            origin,
            exam_slug: Some(slug),
            source_url: Some(candidate.url),
            title,
            year,
            phase,
            format,
            bytes,
            questions,
        })
    })
    .await
    .map_err(|_| ProjectError::bad("Não foi possível analisar o arquivo."))?
    .map_err(ProjectError::bad)
}

#[derive(Default, Serialize)]
pub struct RecentPull {
    added: usize,
    duplicated: usize,
    failed: Vec<String>,
}

pub async fn pull_recent(
    State(state): State<ProjectState>,
    Path(id): Path<i64>,
    Json(input): Json<ExamSelection>,
) -> Result<Json<RecentPull>, ProjectError> {
    let project = project(&state, id)?;
    let (exam, references) = official_catalog(&state, &project)?;
    if exam.slug != input.exam_slug {
        return Err(ProjectError::bad(
            "A banca ativa mudou. Selecione a banca novamente.",
        ));
    }
    let search = state.archives.find(&exam, &references, "").await;
    let candidates = recent_candidates(search.results);
    if candidates.is_empty() {
        return Err(ProjectError::missing(
            "Não há cadernos com ano e fase identificados para esta banca.",
        ));
    }
    let references = Arc::new(references);
    let mut result = RecentPull::default();
    for group in candidates.chunks(4) {
        let mut tasks = tokio::task::JoinSet::new();
        for candidate in group.iter().cloned() {
            let state = state.clone();
            let slug = exam.slug.clone();
            let references = references.clone();
            let (year, phase) = paper_metadata(candidate.year, candidate.phase.clone())?;
            tasks.spawn(async move {
                let title = candidate.title.clone();
                (
                    title,
                    download_and_analyze(&state, slug, references, candidate, year, phase).await,
                )
            });
        }
        while let Some(completed) = tasks.join_next().await {
            match completed {
                Ok((_, Ok(paper))) if state.projects.add_paper(id, &paper)? => result.added += 1,
                Ok((_, Ok(_))) => result.duplicated += 1,
                Ok((title, Err(error))) => result.failed.push(format!("{title} — {}", error.1)),
                Err(_) => result
                    .failed
                    .push("Um caderno não pôde ser analisado.".to_owned()),
            }
        }
    }
    Ok(Json(result))
}

fn save(
    state: &ProjectState,
    id: i64,
    paper: &NewPaper,
) -> Result<(StatusCode, Json<PaperReport>), ProjectError> {
    if !state.projects.add_paper(id, paper)? {
        return Err(ProjectError(
            StatusCode::CONFLICT,
            "Esse caderno já está no projeto.".to_owned(),
        ));
    }
    Ok((StatusCode::CREATED, report(state, id, paper.origin)?))
}

pub async fn download(
    State(state): State<ProjectState>,
    Path((id, paper_id)): Path<(i64, i64)>,
) -> Result<Response, ProjectError> {
    let (bytes, format) = state
        .projects
        .file(id, paper_id)?
        .ok_or_else(|| ProjectError::missing("Arquivo não encontrado no projeto."))?;
    let (mime, filename) = if format == "pdf" {
        ("application/pdf", "attachment; filename=prova.pdf")
    } else {
        (
            "text/plain; charset=utf-8",
            "attachment; filename=prova.txt",
        )
    };
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CONTENT_DISPOSITION, filename),
        ],
        bytes,
    )
        .into_response())
}
