use std::{collections::HashSet, path::Path, sync::Mutex, time::Duration};

use rusqlite::{Connection, params};
use url::Url;

use crate::modules::vestibulares::models::{
    CatalogImport, Exam, PaperSummary, Question, RecordedPaper,
};

pub struct SqliteExamRepository(Mutex<Connection>);

impl SqliteExamRepository {
    pub fn open(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../database/migrations/001_catalogo.sql"
        )))?;
        Ok(Self(Mutex::new(connection)))
    }

    pub fn exams(&self) -> rusqlite::Result<Vec<Exam>> {
        let connection = self.0.lock().expect("conexão SQLite");
        let mut statement = connection.prepare(
            "SELECT slug, name, institution, board, archive_url, note FROM exams ORDER BY name",
        )?;
        statement
            .query_map([], |row| {
                Ok(Exam {
                    slug: row.get(0)?,
                    name: row.get(1)?,
                    institution: row.get(2)?,
                    board: row.get(3)?,
                    archive_url: row.get(4)?,
                    note: row.get(5)?,
                    official_hosts: Vec::new(),
                })
            })?
            .collect()
    }

    pub fn revise_catalog_topics(&self) -> rusqlite::Result<usize> {
        let connection = self.0.lock().expect("conexão SQLite");
        connection.execute(
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../database/revisao-de-conteudos.sql"
            )),
            [],
        )
    }

    pub fn papers(&self, slug: &str) -> rusqlite::Result<Vec<RecordedPaper>> {
        let connection = self.0.lock().expect("conexão SQLite");
        let mut papers = connection.prepare(
            "SELECT id, code, year, edition, phase, title, source_url, answer_url, expected
             FROM papers WHERE exam_slug = ? ORDER BY year DESC, id DESC",
        )?;
        let mut questions = connection.prepare(
            "SELECT number, page, subject, topic, statement, answer, answer_url, label
             FROM questions WHERE paper_id = ? ORDER BY number",
        )?;
        let rows = papers.query_map([slug], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                PaperSummary {
                    code: row.get(1)?,
                    year: row.get(2)?,
                    edition: row.get(3)?,
                    phase: row.get(4)?,
                    title: row.get(5)?,
                    source_url: row.get(6)?,
                    answer_url: row.get(7)?,
                    expected: row.get(8)?,
                    question_count: 0,
                },
            ))
        })?;
        rows.map(|row| {
            let (id, mut summary) = row?;
            let questions = questions
                .query_map([id], |row| {
                    Ok(Question {
                        number: row.get(0)?,
                        label: row.get(7)?,
                        page: row.get(1)?,
                        subject: row.get(2)?,
                        topic: row.get(3)?,
                        statement: row.get(4)?,
                        answer: row.get(5)?,
                        answer_url: row.get(6)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            summary.question_count = questions.len();
            Ok(RecordedPaper { summary, questions })
        })
        .collect()
    }

    pub fn import(
        &self,
        data: &CatalogImport,
        only_if_new: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        validate_catalog(data)?;
        let exam = &data.exam;
        let mut connection = self.0.lock().expect("conexão SQLite");
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if only_if_new
            && transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM exams WHERE slug = ?)",
                [&exam.slug],
                |row| row.get::<_, bool>(0),
            )?
        {
            return Ok(false);
        }
        transaction.execute(
            "INSERT INTO exams VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(slug) DO UPDATE SET
                name = excluded.name, institution = excluded.institution, board = excluded.board,
                archive_url = excluded.archive_url, note = excluded.note",
            params![
                exam.slug,
                exam.name,
                exam.institution,
                exam.board,
                exam.archive_url,
                exam.note
            ],
        )?;
        transaction.execute("DELETE FROM papers WHERE exam_slug = ?", [&exam.slug])?;
        {
            let mut insert_paper = transaction.prepare(
                "INSERT INTO papers (exam_slug, code, year, edition, phase, title, source_url, answer_url, expected)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )?;
            let mut insert_question = transaction.prepare(
                "INSERT INTO questions (paper_id, number, page, subject, topic, statement, answer, answer_url, label)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )?;
            for paper in &data.papers {
                insert_paper.execute(params![
                    exam.slug,
                    paper.code,
                    paper.year,
                    paper.edition,
                    paper.phase,
                    paper.title,
                    paper.source_url,
                    paper.answer_url,
                    paper.expected,
                ])?;
                let id = transaction.last_insert_rowid();
                for question in &paper.questions {
                    insert_question.execute(params![
                        id,
                        question.number,
                        question.page,
                        question.subject,
                        question.topic,
                        question.statement,
                        question.answer,
                        question.answer_url,
                        question.label,
                    ])?;
                }
            }
        }
        transaction.commit()?;
        Ok(true)
    }
}

pub(crate) fn validate_catalog(data: &CatalogImport) -> Result<(), Box<dyn std::error::Error>> {
    let exam = &data.exam;
    let valid_id = |id: &str| {
        !id.is_empty()
            && id.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            })
    };
    if !valid_id(&exam.slug)
        || [&exam.name, &exam.institution, &exam.board]
            .iter()
            .any(|field| field.trim().is_empty())
    {
        return Err("Identificação do vestibular inválida".into());
    }

    let check = |value: &str| -> Result<(), Box<dyn std::error::Error>> {
        let url = Url::parse(value)?;
        if url.scheme() != "https"
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || !exam
                .official_hosts
                .iter()
                .any(|host| url.host_str() == Some(host.as_str()))
        {
            return Err(format!("Origem fora dos domínios oficiais declarados: {value}").into());
        }
        Ok(())
    };
    check(&exam.archive_url)?;

    let mut codes = HashSet::new();
    let mut sources = HashSet::new();
    for paper in &data.papers {
        if !valid_id(&paper.code)
            || !codes.insert(&paper.code)
            || !sources.insert(&paper.source_url)
            || !(1900..=2200).contains(&paper.year)
            || [&paper.phase, &paper.edition, &paper.title]
                .iter()
                .any(|field| field.trim().is_empty())
            || paper.questions.len() > paper.expected
        {
            return Err(format!("Caderno inválido ou duplicado: {}", paper.code).into());
        }
        check(&paper.source_url)?;
        if let Some(url) = &paper.answer_url {
            check(url)?;
        }
        let mut numbers = HashSet::new();
        for question in &paper.questions {
            if !numbers.insert(question.number)
                || question.number == 0
                || question.page == 0
                || question.subject.trim().is_empty()
                || question.statement.trim().is_empty()
                || question
                    .topic
                    .as_ref()
                    .is_some_and(|value| value.trim().is_empty())
            {
                return Err(
                    format!("Questão inválida em {}: {}", paper.code, question.number).into(),
                );
            }
            if let Some(url) = &question.answer_url {
                check(url)?;
            }
        }
    }
    Ok(())
}
