use serde::Deserialize;

use super::{Exam, paper::Paper};

#[derive(Debug, Deserialize)]
pub struct CatalogImport {
    pub exam: Exam,
    pub papers: Vec<Paper>,
}
