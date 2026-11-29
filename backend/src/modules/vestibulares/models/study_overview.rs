use serde::{Deserialize, Serialize};

use super::{Exam, PaperSummary};

#[derive(Debug, Default, Deserialize)]
pub struct StudyFilters {
    pub phase: Option<String>,
    pub subject: Option<String>,
    pub topic: Option<String>,
    pub paper: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TopicFrequency {
    pub subject: String,
    pub name: String,
    pub count: usize,
    pub total: usize,
    pub percentage: f64,
    pub years: Vec<i32>,
    pub trend: &'static str,
    pub priority: &'static str,
}

#[derive(Debug, Serialize)]
pub struct StudyOverview {
    pub exam: Exam,
    pub papers: Vec<PaperSummary>,
    pub subjects: Vec<String>,
    pub phases: Vec<String>,
    pub years: Vec<i32>,
    pub total: usize,
    pub expected: usize,
    pub classified: usize,
    pub topics: Vec<TopicFrequency>,
}
