use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    net::IpAddr,
    sync::LazyLock,
    time::Duration,
};

use regex::Regex;
use scraper::{Html, Selector};
use serde::Serialize;
use url::Url;

use super::{
    super::models::OfficialCandidate,
    paper_analysis::{MAX_PAPER_BYTES, normalize},
};
use crate::modules::vestibulares::models::{Exam, RecordedPaper};

const MAX_ARCHIVE_BYTES: usize = 3 * 1024 * 1024;
static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"20[0-9]{2}|19[7-9][0-9]").unwrap());
static FUVEST_VARIANT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:[-_]v[2-9]|[-_][kqxz])\.pdf$").unwrap());

#[derive(Serialize)]
pub struct OfficialSearch {
    pub online: bool,
    pub results: Vec<OfficialCandidate>,
}

pub struct ArchiveSearch(reqwest::Client);

pub fn recent_candidates(papers: Vec<OfficialCandidate>) -> Vec<OfficialCandidate> {
    let catalogued: BTreeSet<_> = papers
        .iter()
        .filter(|paper| paper.catalogued)
        .filter_map(|paper| Some((paper.year?, paper.phase.clone()?)))
        .collect();
    let mut editions = BTreeMap::<String, BTreeSet<i32>>::new();
    papers
        .into_iter()
        .filter(|paper| {
            let (Some(year), Some(phase)) = (paper.year, &paper.phase) else {
                return false;
            };
            if !paper.catalogued && catalogued.contains(&(year, phase.clone())) {
                return false;
            }
            let years = editions.entry(phase.clone()).or_default();
            if years.contains(&year) || years.len() < 4 {
                years.insert(year);
                return true;
            }
            false
        })
        .take(16)
        .collect()
}

impl ArchiveSearch {
    pub fn new() -> Result<Self, reqwest::Error> {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(9))
            .user_agent("BussolaDoVestibular/0.1")
            .build()
            .map(Self)
    }

    pub async fn find(&self, exam: &Exam, papers: &[RecordedPaper], query: &str) -> OfficialSearch {
        let hosts = trusted_hosts(exam, papers);
        let mut candidates = HashMap::new();
        let mut evidence = HashMap::new();
        for paper in papers {
            let summary = &paper.summary;
            if let Some(url) = official_url(&summary.source_url, &hosts) {
                evidence.insert(url.to_string(), paper);
                candidates.insert(
                    url.to_string(),
                    OfficialCandidate {
                        url: url.to_string(),
                        title: format!("{} · {}", summary.edition, summary.title),
                        year: Some(summary.year),
                        phase: Some(summary.phase.clone()),
                        catalogued: true,
                        matching_questions: 0,
                    },
                );
            }
        }
        let mut online = false;
        if let Some(archive) = official_url(&exam.archive_url, &hosts)
            && let Ok(bytes) = self.download(&archive, MAX_ARCHIVE_BYTES).await
        {
            online = true;
            let (found, editions) = links(&archive, &String::from_utf8_lossy(&bytes), &hosts, exam);
            add_results(&mut candidates, found);
            let mut sources = tokio::task::JoinSet::new();
            for edition in editions.into_iter().take(4) {
                let client = self.0.clone();
                sources.spawn(async move {
                    let data = ArchiveSearch(client)
                        .download(&edition, MAX_ARCHIVE_BYTES)
                        .await;
                    (edition, data)
                });
            }
            while let Some(result) = sources.join_next().await {
                if let Ok((edition, Ok(data))) = result {
                    let (found, _) = links(&edition, &String::from_utf8_lossy(&data), &hosts, exam);
                    add_results(&mut candidates, found);
                }
            }
        }
        OfficialSearch {
            online,
            results: order(candidates.into_values(), query, &evidence),
        }
    }

    pub async fn fetch_paper(&self, item: &OfficialCandidate) -> Result<Vec<u8>, String> {
        // The controller resolves this URL in the bank's catalog or in its current archive.
        let url = Url::parse(&item.url).map_err(|_| "Link oficial inválido.".to_owned())?;
        self.download(&url, MAX_PAPER_BYTES).await
    }

    async fn download(&self, url: &Url, limit: usize) -> Result<Vec<u8>, String> {
        let mut response = self
            .0
            .get(url.clone())
            .send()
            .await
            .map_err(|_| "O site da banca está indisponível agora.".to_owned())?;
        if !response.status().is_success() {
            return Err("A banca não retornou o arquivo solicitado.".to_owned());
        }
        if response
            .content_length()
            .is_some_and(|size| size > limit as u64)
        {
            return Err("O arquivo oficial excede o limite de tamanho.".to_owned());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "A banca interrompeu o download.".to_owned())?
        {
            if bytes.len() + chunk.len() > limit {
                return Err("O arquivo oficial excede o limite de tamanho.".to_owned());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}

fn trusted_hosts(exam: &Exam, papers: &[RecordedPaper]) -> BTreeSet<String> {
    std::iter::once(exam.archive_url.as_str())
        .chain(papers.iter().flat_map(|paper| {
            std::iter::once(paper.summary.source_url.as_str())
                .chain(paper.summary.answer_url.as_deref())
        }))
        .filter_map(|value| Url::parse(value).ok())
        .filter_map(|url| url.host_str().map(str::to_owned))
        .collect()
}

fn official_url(raw: &str, hosts: &BTreeSet<String>) -> Option<Url> {
    let mut url = Url::parse(raw).ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !host.contains('.')
        || host.parse::<IpAddr>().is_ok()
        || host.ends_with(".local")
        || !hosts.contains(host)
    {
        return None;
    }
    url.set_fragment(None);
    Some(url)
}

fn links(
    base: &Url,
    body: &str,
    hosts: &BTreeSet<String>,
    exam: &Exam,
) -> (Vec<OfficialCandidate>, Vec<Url>) {
    let html = Html::parse_document(body);
    let selector = Selector::parse("a[href]").expect("seletor válido");
    let mut results = Vec::new();
    let mut editions = Vec::new();
    for anchor in html.select(&selector) {
        let Some(url) = anchor
            .value()
            .attr("href")
            .and_then(|raw| base.join(raw).ok())
            .and_then(|url| official_url(url.as_ref(), hosts))
        else {
            continue;
        };
        let path = url.path().to_ascii_lowercase();
        let title = anchor
            .text()
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !path.ends_with(".pdf") {
            if exam.slug == "fuvest"
                && path.contains("/acervo-vestibular-")
                && year(&path).is_some_and(|value| value >= 2000)
            {
                editions.push(url);
            }
            continue;
        }
        if exam.slug == "fuvest" && FUVEST_VARIANT.is_match(&path) {
            continue;
        }

        let index = normalize(&format!("{title} {path}"));
        if !["prova", "caderno", "segunda fase dia"]
            .iter()
            .any(|part| index.contains(part))
            || [
                "gabarito",
                "resposta",
                "edital",
                "local de prova",
                "locais",
                "manual",
                "comunicado",
                "simulado",
                "habilidades",
                "guia",
                "correcao",
                "provao",
            ]
            .iter()
            .any(|part| index.contains(part))
        {
            continue;
        }

        let year = [year(&title), year(url.path()), year(base.path())]
            .into_iter()
            .flatten()
            .max();
        let phase = if ["fase2", "segunda fase", "2a fase", "discursiv", "2fase"]
            .iter()
            .any(|part| index.contains(part))
        {
            Some("Discursiva".to_owned())
        } else if exam.slug == "fuvest"
            && ["fase1", "primeira fase", "1a fase"]
                .iter()
                .any(|part| index.contains(part))
        {
            Some("Objetiva".to_owned())
        } else if ["puc-sp", "mackenzie"].contains(&exam.slug.as_str()) {
            Some("Fase única".to_owned())
        } else {
            None
        };
        let title = if title.is_empty() || normalize(&title) == "clique aqui" {
            url.path_segments()
                .and_then(Iterator::last)
                .unwrap_or("Caderno oficial")
                .trim_end_matches(".pdf")
                .replace(['_', '-'], " ")
        } else {
            title
        };
        results.push(OfficialCandidate {
            url: url.into(),
            title,
            year,
            phase,
            catalogued: false,
            matching_questions: 0,
        });
    }
    editions.sort_by(|a, b| {
        year(b.path())
            .cmp(&year(a.path()))
            .then(a.as_str().cmp(b.as_str()))
    });
    editions.dedup();
    (results, editions)
}

fn add_results(existing: &mut HashMap<String, OfficialCandidate>, new: Vec<OfficialCandidate>) {
    for result in new {
        existing.entry(result.url.clone()).or_insert(result);
    }
}

fn year(value: &str) -> Option<i32> {
    YEAR.find_iter(value)
        .filter_map(|found| found.as_str().parse().ok())
        .max()
}

fn order(
    papers: impl Iterator<Item = OfficialCandidate>,
    query: &str,
    evidence: &HashMap<String, &RecordedPaper>,
) -> Vec<OfficialCandidate> {
    let query = normalize(query);
    let mut requested_years = BTreeSet::new();
    let terms: BTreeSet<_> = query
        .split_whitespace()
        .filter(|word| {
            if let Ok(value) = word.parse::<i32>()
                && (1900..=2200).contains(&value)
            {
                requested_years.insert(value);
                return false;
            }
            true
        })
        .collect();
    let mut results: Vec<_> = papers
        .filter_map(|mut paper| {
            if !requested_years.is_empty()
                && paper
                    .year
                    .is_none_or(|year| !requested_years.contains(&year))
            {
                return None;
            }
            let title = normalize(&format!(
                "{} {} {}",
                paper.title,
                paper.phase.as_deref().unwrap_or_default(),
                paper.year.unwrap_or_default()
            ));
            let all = format!("{title} {}", normalize(&paper.url));
            let words: BTreeSet<_> = all.split_whitespace().collect();
            let score = if terms.is_empty() {
                0
            } else if terms.is_subset(&words) {
                3 * usize::from(title.contains(&query))
                    + terms
                        .iter()
                        .filter(|&&term| title.split_whitespace().any(|word| word == term))
                        .count()
            } else {
                let remaining: Vec<_> = terms.difference(&words).copied().collect();
                let mut topic_matches = 0;
                for question in &evidence.get(&paper.url)?.questions {
                    let label = normalize(&format!(
                        "{} {}",
                        question.subject,
                        question.topic.as_deref().unwrap_or_default()
                    ));
                    if remaining
                        .iter()
                        .all(|term| label.split_whitespace().any(|word| word == *term))
                    {
                        topic_matches += 1;
                        paper.matching_questions += 1;
                    } else {
                        let detail = format!("{label} {}", normalize(&question.statement));
                        if remaining
                            .iter()
                            .all(|term| detail.split_whitespace().any(|word| word == *term))
                        {
                            paper.matching_questions += 1;
                        }
                    }
                }
                if paper.matching_questions == 0 {
                    return None;
                }
                usize::from(topic_matches > 0) * 3 + paper.matching_questions.min(5)
            };
            Some((score, paper))
        })
        .collect();
    results.sort_by(|(a_score, a), (b_score, b)| {
        b_score
            .cmp(a_score)
            .then_with(|| b.year.cmp(&a.year))
            .then_with(|| b.catalogued.cmp(&a.catalogued))
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.url.cmp(&b.url))
    });
    results
        .into_iter()
        .take(80)
        .map(|(_, result)| result)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::vestibulares::models::{PaperSummary, Question};

    #[test]
    fn approved_archive_extracts_exam_not_key_or_off_domain_links() {
        let exam = Exam {
            slug: "fuvest".to_owned(),
            name: "Fuvest".to_owned(),
            institution: "USP".to_owned(),
            board: "Fuvest".to_owned(),
            archive_url: "https://www.fuvest.br/acervo-vestibular".to_owned(),
            note: String::new(),
            official_hosts: vec![],
        };
        let hosts = trusted_hosts(&exam, &[]);
        let base = Url::parse(&exam.archive_url).unwrap();
        let html = r#"<a href="/wp-content/uploads/fuvest2026-fase2-dia1-prova.pdf#intro">1º dia</a>
          <a href="/wp-content/uploads/fuvest2026-fase2-dia1-respostas-esperadas.pdf">Resposta</a>
          <a href="/wp-content/uploads/fuvest2026-fase1-prova-V2.pdf">Prova V2</a>
          <a href="https://espelho.example/prova.pdf">Prova externa</a>
          <a href="/acervo-vestibular-2026/">2026</a>"#;
        let (papers, editions) = links(&base, html, &hosts, &exam);
        assert_eq!(papers.len(), 1);
        assert!(papers[0].url.ends_with("prova.pdf"));
        assert_eq!(papers[0].phase.as_deref(), Some("Discursiva"));
        assert_eq!(editions.len(), 1);
        assert_eq!(
            order(papers.into_iter(), "discursíva 2026", &HashMap::new()).len(),
            1
        );
    }

    #[test]
    fn recent_editions_keep_multiple_days_and_exclude_extra_variants() {
        let make = |year, phase: &str, code: &str, catalogued| OfficialCandidate {
            url: format!("https://exam.edu.br/{code}.pdf"),
            title: code.to_owned(),
            year: Some(year),
            phase: Some(phase.to_owned()),
            catalogued,
            matching_questions: 0,
        };
        let papers = [
            make(2027, "Objetiva", "v1", true),
            make(2027, "Objetiva", "v2", false),
            make(2026, "Discursiva", "dia1", true),
            make(2026, "Discursiva", "dia2", true),
            make(2026, "Objetiva", "2026", true),
            make(2025, "Objetiva", "2025", true),
            make(2024, "Objetiva", "2024", true),
            make(2023, "Objetiva", "2023", true),
        ];
        let selected = recent_candidates(order(papers.into_iter(), "", &HashMap::new()));
        let titles: Vec<_> = selected.iter().map(|paper| paper.title.as_str()).collect();
        assert_eq!(titles.len(), 6);
        assert!(titles.contains(&"dia1") && titles.contains(&"dia2"));
        assert!(!titles.contains(&"v2") && !titles.contains(&"2023"));
    }

    #[test]
    fn query_combines_edition_with_question_topics() {
        let url = "https://exam.edu.br/prova.pdf".to_owned();
        let candidate = OfficialCandidate {
            url: url.clone(),
            title: "Caderno oficial".to_owned(),
            year: Some(2026),
            phase: Some("Objetiva".to_owned()),
            catalogued: true,
            matching_questions: 0,
        };
        let record = RecordedPaper {
            summary: PaperSummary {
                code: "a".to_owned(),
                year: 2026,
                edition: "2026".to_owned(),
                phase: "Objetiva".to_owned(),
                title: "Caderno oficial".to_owned(),
                source_url: url.clone(),
                answer_url: None,
                expected: 2,
                question_count: 2,
            },
            questions: vec![
                Question {
                    number: 1,
                    label: None,
                    page: 1,
                    subject: "Matemática".to_owned(),
                    topic: Some("Geometria plana".to_owned()),
                    statement: "Calcule a área com dados de 2025.".to_owned(),
                    answer: None,
                    answer_url: None,
                },
                Question {
                    number: 2,
                    label: None,
                    page: 1,
                    subject: "Biologia".to_owned(),
                    topic: Some("Genética".to_owned()),
                    statement: "Observe o genótipo.".to_owned(),
                    answer: None,
                    answer_url: None,
                },
            ],
        };
        let evidence = HashMap::from([(url, &record)]);
        let found = order(
            [candidate.clone()].into_iter(),
            "2026 geometría plana",
            &evidence,
        );
        assert_eq!(found[0].matching_questions, 1);
        assert!(order([candidate].into_iter(), "2025 geometria plana", &evidence).is_empty());
    }
}
