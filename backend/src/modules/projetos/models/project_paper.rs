use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperOrigin {
    Uploaded,
    Official,
}

impl PaperOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uploaded => "enviada",
            Self::Official => "oficial",
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct QuestionAnalysis {
    pub label: String,
    pub page: u32,
    pub statement: String,
    pub subject: Option<String>,
    pub topic: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProjectPaper {
    pub id: i64,
    pub title: String,
    pub year: i32,
    pub phase: String,
    pub format: String,
    pub source_url: Option<String>,
    pub questions: Vec<QuestionAnalysis>,
}

pub struct NewPaper {
    pub origin: PaperOrigin,
    pub exam_slug: Option<String>,
    pub source_url: Option<String>,
    pub title: String,
    pub year: i32,
    pub phase: String,
    pub format: String,
    pub bytes: Vec<u8>,
    pub questions: Vec<QuestionAnalysis>,
}

#[derive(Debug, Serialize)]
pub struct TopicSummary {
    pub subject: String,
    pub topic: String,
    pub count: usize,
    pub subject_total: usize,
    pub years: Vec<i32>,
    pub trend: &'static str,
    pub priority: &'static str,
}

#[derive(Debug, Default, Deserialize)]
pub struct PaperFilters {
    pub phase: Option<String>,
    pub subject: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PaperReport {
    pub papers: Vec<ProjectPaper>,
    pub phases: Vec<String>,
    pub subjects: Vec<String>,
    pub total: usize,
    pub classified: usize,
    pub topics: Vec<TopicSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OfficialCandidate {
    pub url: String,
    pub title: String,
    pub year: Option<i32>,
    pub phase: Option<String>,
    pub catalogued: bool,
    pub matching_questions: usize,
}
