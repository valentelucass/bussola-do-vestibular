use std::{path::Path, sync::Mutex, time::Duration};

use rusqlite::{Connection, OptionalExtension, Row, params};
use sha2::{Digest, Sha256};

use super::super::models::{NewPaper, PaperOrigin, Project, ProjectPaper, QuestionAnalysis};

pub struct SqliteProjectRepository(Mutex<Connection>);

impl SqliteProjectRepository {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../database/migrations/002_projetos.sql"
        )))?;
        Ok(Self(Mutex::new(connection)))
    }

    pub fn list(&self) -> rusqlite::Result<Vec<Project>> {
        self.0
            .lock()
            .expect("conexão SQLite")
            .prepare("SELECT id, name, exam_slug FROM projects ORDER BY id DESC")?
            .query_map([], read_project)?
            .collect()
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Project>> {
        self.0
            .lock()
            .expect("conexão SQLite")
            .query_row(
                "SELECT id, name, exam_slug FROM projects WHERE id = ?",
                [id],
                read_project,
            )
            .optional()
    }

    pub fn create(&self, name: &str) -> rusqlite::Result<Project> {
        let connection = self.0.lock().expect("conexão SQLite");
        connection.query_row(
            "INSERT INTO projects (name) VALUES (?) RETURNING id, name, exam_slug",
            [name],
            read_project,
        )
    }

    pub fn select_exam(&self, id: i64, slug: &str) -> rusqlite::Result<Option<Project>> {
        self.0
            .lock()
            .expect("conexão SQLite")
            .query_row(
                "UPDATE projects SET exam_slug = ? WHERE id = ? RETURNING id, name, exam_slug",
                params![slug, id],
                read_project,
            )
            .optional()
    }

    pub fn papers(&self, id: i64, origin: PaperOrigin) -> rusqlite::Result<Vec<ProjectPaper>> {
        self.0.lock().expect("conexão SQLite")
            .prepare(
                "SELECT id, title, year, phase, format, source_url, questions_json
                 FROM project_papers
                 WHERE project_id = ? AND origin = ?
                   AND (exam_slug IS NULL OR exam_slug = (SELECT exam_slug FROM projects WHERE id = ?))
                 ORDER BY year DESC, id DESC",
            )?
            .query_map(params![id, origin.as_str(), id], |row| {
                let questions: String = row.get(6)?;
                Ok(ProjectPaper {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    year: row.get(2)?,
                    phase: row.get(3)?,
                    format: row.get(4)?,
                    source_url: row.get(5)?,
                    questions: serde_json::from_str(&questions).map_err(|err| {
                        rusqlite::Error::FromSqlConversionFailure(
                            6, rusqlite::types::Type::Text, Box::new(err),
                        )
                    })?,
                })
            })?
            .collect()
    }

    pub fn add_paper(&self, id: i64, paper: &NewPaper) -> rusqlite::Result<bool> {
        let questions = serde_json::to_string(&paper.questions)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        let fingerprint = Sha256::digest(&paper.bytes);
        let changed = self.0.lock().expect("conexão SQLite").execute(
            "INSERT INTO project_papers
              (project_id, origin, exam_slug, source_url, title, year, phase, format, fingerprint, payload, questions_json)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT DO NOTHING",
            params![id, paper.origin.as_str(), paper.exam_slug, paper.source_url, paper.title, paper.year,
                paper.phase, paper.format, &fingerprint[..], paper.bytes, questions],
        )?;
        Ok(changed != 0)
    }

    pub fn file(
        &self,
        project_id: i64,
        paper_id: i64,
    ) -> rusqlite::Result<Option<(Vec<u8>, String)>> {
        self.0
            .lock()
            .expect("conexão SQLite")
            .query_row(
                "SELECT payload, format FROM project_papers WHERE project_id = ? AND id = ?",
                params![project_id, paper_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
    }

    pub fn uploaded_source(
        &self,
        project_id: i64,
        paper_id: i64,
    ) -> rusqlite::Result<Option<(String, Vec<u8>, String)>> {
        self.0
            .lock()
            .expect("conexão SQLite")
            .query_row(
                "SELECT title, payload, questions_json FROM project_papers
             WHERE project_id = ? AND id = ? AND origin = ?",
                params![project_id, paper_id, PaperOrigin::Uploaded.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
    }

    pub fn update_uploaded_analysis(
        &self,
        project_id: i64,
        paper_id: i64,
        previous: &str,
        questions: &[QuestionAnalysis],
    ) -> rusqlite::Result<bool> {
        let questions = serde_json::to_string(questions)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        let changed = self.0.lock().expect("conexão SQLite").execute(
            "UPDATE project_papers SET questions_json = ?
             WHERE project_id = ? AND id = ? AND origin = ? AND questions_json = ?",
            params![
                questions,
                project_id,
                paper_id,
                PaperOrigin::Uploaded.as_str(),
                previous
            ],
        )?;
        Ok(changed != 0)
    }
}

fn read_project(row: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        exam_slug: row.get(2)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::vestibulares::repositories::SqliteExamRepository;

    #[test]
    fn papers_are_private_to_project_and_origin_and_duplicate_bytes_match_once() {
        let path = Path::new(":memory:");
        let connection = Connection::open(path).unwrap();
        connection
            .execute_batch(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../database/migrations/001_catalogo.sql"
            )))
            .unwrap();
        connection
            .execute_batch(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../database/migrations/002_projetos.sql"
            )))
            .unwrap();
        connection.execute("INSERT INTO exams VALUES ('banca', 'Banca', 'Instituição', 'Banca', 'https://example.edu', '')", []).unwrap();
        let repo = SqliteProjectRepository(Mutex::new(connection));
        let project = repo.create("Projeto 1").unwrap();
        let other = repo.create("Projeto 2").unwrap();
        repo.select_exam(project.id, "banca").unwrap();
        let mut paper = NewPaper {
            origin: PaperOrigin::Uploaded,
            exam_slug: None,
            source_url: None,
            title: "Prova".into(),
            year: 2026,
            phase: "Objetiva".into(),
            format: "txt".into(),
            bytes: b"Arquivo de teste".to_vec(),
            questions: vec![],
        };
        assert!(repo.add_paper(project.id, &paper).unwrap());
        assert!(!repo.add_paper(project.id, &paper).unwrap());
        paper.origin = PaperOrigin::Official;
        paper.exam_slug = Some("banca".to_owned());
        paper.source_url = Some("https://example.edu/prova.pdf".to_owned());
        assert!(repo.add_paper(project.id, &paper).unwrap());
        let uploaded = repo.papers(project.id, PaperOrigin::Uploaded).unwrap();
        assert_eq!(uploaded.len(), 1);
        assert!(uploaded[0].source_url.is_none());
        let uploaded_id = uploaded[0].id;
        let (_, original, previous) = repo
            .uploaded_source(project.id, uploaded_id)
            .unwrap()
            .unwrap();
        assert_eq!(original, paper.bytes);
        assert!(
            repo.uploaded_source(other.id, uploaded_id)
                .unwrap()
                .is_none()
        );
        let official_id = repo.papers(project.id, PaperOrigin::Official).unwrap()[0].id;
        assert!(
            repo.uploaded_source(project.id, official_id)
                .unwrap()
                .is_none()
        );
        let revised = [QuestionAnalysis {
            label: "01".into(),
            page: 1,
            statement: "Enunciado recuperado".into(),
            subject: Some("Matemática".into()),
            topic: None,
        }];
        assert!(
            !repo
                .update_uploaded_analysis(other.id, uploaded_id, &previous, &revised)
                .unwrap()
        );
        assert!(
            !repo
                .update_uploaded_analysis(project.id, official_id, &previous, &revised)
                .unwrap()
        );
        assert!(
            repo.update_uploaded_analysis(project.id, uploaded_id, &previous, &revised)
                .unwrap()
        );
        assert!(
            !repo
                .update_uploaded_analysis(project.id, uploaded_id, &previous, &revised)
                .unwrap()
        );
        assert_eq!(
            repo.papers(project.id, PaperOrigin::Uploaded).unwrap()[0]
                .questions
                .len(),
            1
        );
        assert_eq!(
            repo.papers(project.id, PaperOrigin::Official)
                .unwrap()
                .len(),
            1
        );
        assert!(
            repo.papers(other.id, PaperOrigin::Uploaded)
                .unwrap()
                .is_empty()
        );
        assert!(repo.file(other.id, uploaded[0].id).unwrap().is_none());
        let _separate_api = SqliteExamRepository::open(path).unwrap();
    }
}
