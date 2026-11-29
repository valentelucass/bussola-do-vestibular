use serde::{Deserialize, Serialize};

use super::PaperSummary;

#[derive(Debug, Serialize, Deserialize)]
pub struct Question {
    pub number: u32,
    pub label: Option<String>,
    pub page: u32,
    pub subject: String,
    pub topic: Option<String>,
    pub statement: String,
    pub answer: Option<String>,
    pub answer_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct QuestionResult<'a> {
    pub paper: &'a PaperSummary,
    #[serde(flatten)]
    pub question: &'a Question,
}
