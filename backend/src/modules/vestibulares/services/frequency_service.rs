use std::collections::{BTreeMap, BTreeSet};

use crate::modules::vestibulares::models::{
    Exam, Question, RecordedPaper, StudyFilters, StudyOverview, TopicFrequency,
};

pub fn matches_question(question: &Question, filters: &StudyFilters) -> bool {
    filters
        .subject
        .as_ref()
        .is_none_or(|subject| question.subject == *subject)
        && filters
            .topic
            .as_ref()
            .is_none_or(|topic| question.topic.as_ref() == Some(topic))
}

pub fn summarize(exam: Exam, papers: Vec<RecordedPaper>, filters: &StudyFilters) -> StudyOverview {
    let mut phases = BTreeSet::new();
    let mut subjects = BTreeSet::new();
    let mut years = BTreeSet::new();
    let mut totals: BTreeMap<String, (usize, BTreeSet<i32>)> = BTreeMap::new();
    let mut occurrences: BTreeMap<(String, String), (usize, BTreeSet<i32>)> = BTreeMap::new();
    let mut total = 0;
    let mut expected = 0;
    let mut classified = 0;
    let mut selected = Vec::new();

    for paper in papers {
        phases.insert(paper.summary.phase.clone());
        if filters
            .phase
            .as_ref()
            .is_some_and(|phase| paper.summary.phase != *phase)
        {
            continue;
        }
        years.insert(paper.summary.year);
        expected += paper.summary.expected;
        for question in paper.questions {
            subjects.insert(question.subject.clone());
            if !matches_question(&question, filters) {
                continue;
            }
            total += 1;
            let subject_total = totals.entry(question.subject.clone()).or_default();
            subject_total.0 += 1;
            subject_total.1.insert(paper.summary.year);
            if let Some(topic) = question.topic {
                classified += 1;
                let occurrence = occurrences.entry((question.subject, topic)).or_default();
                occurrence.0 += 1;
                occurrence.1.insert(paper.summary.year);
            }
        }
        selected.push(paper.summary);
    }

    let mut topics: Vec<_> = occurrences
        .into_iter()
        .map(|((subject, name), (count, seen))| {
            let (denominator, years) = &totals[&subject];
            TopicFrequency {
                subject,
                name,
                count,
                total: *denominator,
                percentage: count as f64 / *denominator as f64 * 100.0,
                trend: trend(years, &seen),
                years: seen.into_iter().collect(),
                priority: "depois",
            }
        })
        .collect();
    topics.sort_by(|left, right| {
        right
            .percentage
            .total_cmp(&left.percentage)
            .then_with(|| right.count.cmp(&left.count))
            .then_with(|| left.name.cmp(&right.name))
    });
    let mut ranks = BTreeMap::new();
    for topic in &mut topics {
        let rank = ranks.entry(topic.subject.clone()).or_insert(0);
        *rank += 1;
        topic.priority = study_priority(*rank);
    }

    StudyOverview {
        exam,
        papers: selected,
        subjects: subjects.into_iter().collect(),
        phases: phases.into_iter().collect(),
        years: years.into_iter().collect(),
        total,
        expected,
        classified,
        topics,
    }
}

pub(crate) fn study_priority(rank: usize) -> &'static str {
    match rank {
        1..=3 => "primeiro",
        4..=6 => "reforco",
        _ => "depois",
    }
}

pub(crate) fn trend(years: &BTreeSet<i32>, seen: &BTreeSet<i32>) -> &'static str {
    if years.len() < 2 {
        return "insuficiente";
    }
    if years == seen {
        return "todos";
    }
    if seen.last() != years.last() {
        return "sumiu";
    }
    if years
        .iter()
        .rev()
        .take_while(|year| seen.contains(year))
        .count()
        == seen.len()
    {
        return "recente";
    }
    "intermitente"
}

#[cfg(test)]
mod tests {
    use super::trend;
    use std::collections::BTreeSet;

    #[test]
    fn distingue_presenca_continua_recente_ausente_e_intermitente() {
        let years = BTreeSet::from([2023, 2024, 2025, 2026]);
        assert_eq!(trend(&years, &years), "todos");
        assert_eq!(trend(&years, &BTreeSet::from([2025, 2026])), "recente");
        assert_eq!(trend(&years, &BTreeSet::from([2023, 2025])), "sumiu");
        assert_eq!(trend(&years, &BTreeSet::from([2023, 2026])), "intermitente");
        assert_eq!(
            trend(&BTreeSet::from([2026]), &BTreeSet::from([2026])),
            "insuficiente"
        );
    }
}
