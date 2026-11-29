use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::LazyLock,
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::super::models::{PaperReport, ProjectPaper, QuestionAnalysis, TopicSummary};
use crate::modules::vestibulares::models::RecordedPaper;

pub const MAX_PAPER_BYTES: usize = 12 * 1024 * 1024;

static QUESTION_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^(?:(?:quest[aã]o(?:\s+n[º°o.]?\.?\s*)?|q\s*)\s*([a-z]?\d{1,3})(?:\b|$)|\{(\d{1,3})\}|([a-z]?\d{1,3})(?:[.)–-](?:\s|$)|$))"
).expect("padrão de questão")
});

pub fn normalize(value: &str) -> String {
    value
        .nfd()
        .filter(|ch| !is_combining_mark(*ch))
        .flat_map(char::to_lowercase)
        .map(|ch| if ch.is_alphanumeric() { ch } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn analyze(
    bytes: &[u8],
    filename: &str,
    references: &[RecordedPaper],
) -> Result<(String, Vec<QuestionAnalysis>), String> {
    if bytes.is_empty() || bytes.len() > MAX_PAPER_BYTES {
        return Err("O arquivo deve ter entre 1 byte e 12 MB.".to_owned());
    }
    let pdf = bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|window| window == b"%PDF-");
    let (format, pages) = if pdf {
        let document = lopdf::Document::load_mem(bytes)
            .map_err(|_| "Não foi possível ler o PDF.".to_owned())?;
        if document.is_encrypted() {
            return Err("Envie uma cópia do PDF sem senha.".to_owned());
        }
        let page_ids = document.get_pages();
        if page_ids.len() > 100 {
            return Err("Separe a prova em arquivos de até 100 páginas.".to_owned());
        }
        let pages: Vec<_> = page_ids
            .keys()
            .map(|&page| document.extract_text(&[page]).unwrap_or_default())
            .collect();
        ("pdf", pages)
    } else if filename.to_ascii_lowercase().ends_with(".txt") {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| "Salve o TXT com codificação UTF-8.".to_owned())?;
        ("txt", text.split('\u{000c}').map(str::to_owned).collect())
    } else {
        return Err("Envie um arquivo PDF ou TXT.".to_owned());
    };
    let classifier = Classifier::new(references);
    Ok((format.to_owned(), extract_questions(&pages, &classifier)))
}

fn extract_questions(pages: &[String], classifier: &Classifier<'_>) -> Vec<QuestionAnalysis> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut current: Option<(String, u32, String)> = None;

    let mut save = |question: Option<(String, u32, String)>| {
        if let Some((label, page, statement)) = question {
            let statement: String = statement.trim().chars().take(8000).collect();
            if statement.is_empty() || result.len() >= 250 || !seen.insert(label.clone()) {
                return;
            }
            let (subject, topic) = classifier
                .classify(&statement)
                .map_or((None, None), |(subject, topic)| {
                    (Some(subject.to_owned()), Some(topic.to_owned()))
                });
            result.push(QuestionAnalysis {
                label,
                page,
                statement,
                subject,
                topic,
            });
        }
    };

    for (index, page) in pages.iter().enumerate() {
        for line in page.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if let Some(match_) = QUESTION_HEADING.captures(line).filter(|parts| {
                let label = parts.iter().skip(1).flatten().next().unwrap().as_str();
                let number = label
                    .trim_start_matches(|ch: char| ch.is_ascii_alphabetic())
                    .parse::<u32>()
                    .unwrap_or(0);
                let whole = parts.get(0).unwrap().as_str();
                (1..=250).contains(&number)
                    && (parts.get(3).is_none()
                        || whole.len() < line.len()
                        || label.len() >= 2 && (current.is_some() || number == 1))
            }) {
                save(current.take());
                let raw = match_.iter().skip(1).flatten().next().unwrap().as_str();
                let digits = raw.trim_start_matches(|ch: char| ch.is_ascii_alphabetic());
                let prefix = raw[..raw.len() - digits.len()].to_ascii_uppercase();
                let number: u32 = digits.parse().expect("número validado");
                let label = format!("{prefix}{number:02}");
                let statement = line[match_.get(0).unwrap().end()..]
                    .trim_start_matches([':', '.', ' ', ')', '-'])
                    .to_owned();
                current = Some((label, index as u32 + 1, statement));
            } else if let Some((_, _, statement)) = &mut current
                && statement.len() < 32_000
            {
                if !statement.is_empty() {
                    statement.push('\n');
                }
                statement.push_str(line);
            }
        }
    }
    save(current);
    result
}

const TERM_GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "Matemática",
        "Geometria plana",
        &[
            "geometria plana",
            "teorema de pitagoras",
            "area do triangulo",
            "perimetro do triangulo",
        ],
    ),
    (
        "Matemática",
        "Geometria espacial",
        &[
            "geometria espacial",
            "volume do cilindro",
            "volume do cone",
            "volume da esfera",
        ],
    ),
    (
        "Matemática",
        "Funções e equações",
        &[
            "funcao quadratica",
            "equacao de segundo grau",
            "funcao exponencial",
            "funcao afim",
        ],
    ),
    (
        "Matemática",
        "Probabilidade e combinatória",
        &[
            "analise combinatoria",
            "calcule a probabilidade",
            "qual a probabilidade",
            "probabilidade de",
        ],
    ),
    (
        "Biologia",
        "Genética",
        &[
            "primeira lei de mendel",
            "segunda lei de mendel",
            "heranca genetica",
            "alelo recessivo",
            "alelo dominante",
            "genotipo",
        ],
    ),
    (
        "Biologia",
        "Citologia",
        &[
            "mitose e meiose",
            "membrana plasmatica",
            "organelas celulares",
        ],
    ),
    (
        "Biologia",
        "Ecologia",
        &["cadeia alimentar", "niveis troficos", "sucessao ecologica"],
    ),
    (
        "Física",
        "Cinemática",
        &[
            "movimento retilineo",
            "aceleracao constante",
            "velocidade media",
            "queda livre",
        ],
    ),
    (
        "Física",
        "Eletricidade e magnetismo",
        &[
            "lei de ohm",
            "corrente eletrica",
            "campo magnetico",
            "circuito eletrico",
        ],
    ),
    (
        "Química",
        "Estequiometria",
        &[
            "reagente limitante",
            "balanceamento da equacao",
            "massa molar",
        ],
    ),
    (
        "Química",
        "Química orgânica",
        &[
            "isomeria optica",
            "funcao organica",
            "cadeia carbonica",
            "hidrocarboneto",
        ],
    ),
    (
        "Geografia",
        "Cartografia",
        &[
            "escala cartografica",
            "coordenadas geograficas",
            "projecao cartografica",
        ],
    ),
    (
        "História",
        "Brasil República",
        &[
            "getulio vargas",
            "ditadura militar brasileira",
            "republica velha",
        ],
    ),
    (
        "História",
        "Brasil Colônia",
        &[
            "brasil colonial",
            "pacto colonial",
            "capitanias hereditarias",
        ],
    ),
];

type Tokens = BTreeSet<String>;

fn tokens(normalized: &str) -> Tokens {
    normalized
        .split_whitespace()
        .filter(|word| word.len() >= 4)
        .map(str::to_owned)
        .collect()
}

struct Classifier<'a> {
    examples: Vec<(&'a str, &'a str, Tokens)>,
}

impl<'a> Classifier<'a> {
    fn new(papers: &'a [RecordedPaper]) -> Self {
        let examples = papers
            .iter()
            .flat_map(|paper| paper.questions.iter())
            .filter_map(|question| {
                if question.statement.chars().count() < 120 {
                    return None;
                }
                Some((
                    question.subject.as_str(),
                    question.topic.as_deref()?,
                    tokens(&normalize(&question.statement)),
                ))
            })
            .collect();
        Self { examples }
    }

    fn classify(&self, text: &str) -> Option<(&str, &str)> {
        let normalized = normalize(text);
        let query = tokens(&normalized);
        let mut best = None;
        let mut max = 0;
        let mut conflict = false;
        for (subject, topic, example) in &self.examples {
            let common = query.intersection(example).count();
            if common < 8 || query.is_empty() || example.is_empty() {
                continue;
            }
            let score = 200 * common / (query.len() + example.len());
            if score < 68 {
                continue;
            }
            if score > max {
                best = Some((*subject, *topic));
                max = score;
                conflict = false;
            } else if score == max && best != Some((*subject, *topic)) {
                conflict = true;
            }
        }
        if !conflict && best.is_some() {
            return best;
        }

        let normalized = format!(" {normalized} ");
        let mut matches = TERM_GROUPS.iter().filter(|(_, _, terms)| {
            terms
                .iter()
                .any(|term| normalized.contains(&format!(" {term} ")))
        });
        let (subject, topic, _) = matches.next()?;
        matches.next().is_none().then_some((*subject, *topic))
    }
}

pub fn summarize(papers: Vec<ProjectPaper>) -> PaperReport {
    let mut totals = BTreeMap::new();
    let mut counts = BTreeMap::<(String, String), (usize, BTreeSet<i32>)>::new();
    let mut total = 0;
    let mut classified = 0;
    for paper in &papers {
        for question in &paper.questions {
            total += 1;
            if let Some(subject) = &question.subject {
                *totals.entry(subject.clone()).or_insert(0) += 1;
                if let Some(topic) = &question.topic {
                    classified += 1;
                    let (count, years) =
                        counts.entry((subject.clone(), topic.clone())).or_default();
                    *count += 1;
                    years.insert(paper.year);
                }
            }
        }
    }
    let mut topics: Vec<_> = counts
        .into_iter()
        .map(|((subject, topic), (count, years))| {
            let subject_total = totals[&subject];
            TopicSummary {
                subject,
                topic,
                count,
                subject_total,
                years: years.into_iter().collect(),
            }
        })
        .collect();
    topics.sort_by(|a, b| {
        (b.count * a.subject_total)
            .cmp(&(a.count * b.subject_total))
            .then(a.topic.cmp(&b.topic))
    });
    PaperReport {
        papers,
        total,
        classified,
        topics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_questions_and_keeps_ambiguous_content_unclassified() {
        let text = "Instruções da prova\nQuestão 01\nUse o teorema de Pitágoras para calcular a hipotenusa.\n\u{000c}Questão 02: Texto livre.\nQuestão 2\nRodapé repetido";
        let (format, questions) = analyze(text.as_bytes(), "prova.txt", &[]).unwrap();
        assert_eq!(format, "txt");
        assert_eq!(questions.len(), 2);
        assert_eq!(questions[0].topic.as_deref(), Some("Geometria plana"));
        assert_eq!(questions[1].page, 2);
        assert!(questions[1].topic.is_none());
    }

    #[test]
    fn rejects_non_proofs_and_does_not_invent_questions() {
        assert!(analyze(b"<html>text</html>", "prova.pdf", &[]).is_err());
        let (_, questions) = analyze(b"Texto sem numeracao", "prova.txt", &[]).unwrap();
        assert!(questions.is_empty());
    }

    #[test]
    fn normalizes_accents_and_word_boundaries() {
        assert_eq!(normalize("GEOMÉTRIA-plana — 2026"), "geometria plana 2026");
    }
}
