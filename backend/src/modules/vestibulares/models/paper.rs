use serde::{Deserialize, Serialize};

use super::Question;

#[derive(Debug, Serialize, Deserialize)]
pub struct Paper {
    pub code: String,
    pub year: i32,
    pub edition: String,
    pub phase: String,
    pub title: String,
    pub source_url: String,
    pub answer_url: Option<String>,
    pub expected: usize,
    #[serde(default)]
    pub questions: Vec<Question>,
}

#[derive(Debug, Serialize)]
pub struct PaperSummary {
    pub code: String,
    pub year: i32,
    pub edition: String,
    pub phase: String,
    pub title: String,
    pub source_url: String,
    pub answer_url: Option<String>,
    pub expected: usize,
    pub question_count: usize,
}

pub struct RecordedPaper {
    pub summary: PaperSummary,
    pub questions: Vec<Question>,
}
