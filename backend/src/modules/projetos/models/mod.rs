mod project;
mod project_paper;

pub use project::{ExamSelection, NewProject, Project};
pub use project_paper::{
    NewPaper, OfficialCandidate, PaperFilters, PaperOrigin, PaperReport, ProjectPaper,
    QuestionAnalysis, TopicSummary,
};
