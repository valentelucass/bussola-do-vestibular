use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Exam {
    pub slug: String,
    pub name: String,
    pub institution: String,
    pub board: String,
    pub archive_url: String,
    #[serde(default)]
    pub note: String,
    #[serde(skip_serializing)]
    pub official_hosts: Vec<String>,
}
