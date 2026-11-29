use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::LazyLock,
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::super::models::{
    PaperFilters, PaperReport, ProjectPaper, QuestionAnalysis, TopicSummary,
};
use crate::modules::vestibulares::models::RecordedPaper;
use crate::modules::vestibulares::{study_priority, trend};

pub const MAX_PAPER_BYTES: usize = 12 * 1024 * 1024;

static QUESTION_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^(?:(?:quest[aã]o(?:\s+n[º°o.]?\.?\s*)?|q\s*)\s*([a-z]?\d{1,3})(?:\b|$)|\{(\d{1,3})\}|([a-z]?\d{1,3})(?:[.)–-](?:\s|$)|$))"
).expect("padrão de questão")
});
static FRAGMENTED_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*\{\s*((?:[0-9]\s*){1,3})\}").expect("marcador do caderno")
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
    let uses_braces = pages.iter().any(|page| FRAGMENTED_MARKER.is_match(page));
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
        let page = FRAGMENTED_MARKER.replace_all(page, |matched: &regex::Captures<'_>| {
            let label: String = matched[1].chars().filter(char::is_ascii_digit).collect();
            format!("{{{label}}}")
        });
        for line in page.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if let Some(match_) = QUESTION_HEADING.captures(line).filter(|parts| {
                if uses_braces && parts.get(2).is_none() {
                    return false;
                }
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

pub fn summarize(mut papers: Vec<ProjectPaper>, filters: &PaperFilters) -> PaperReport {
    let phases: BTreeSet<_> = papers.iter().map(|paper| paper.phase.clone()).collect();
    if let Some(phase) = &filters.phase {
        papers.retain(|paper| &paper.phase == phase);
    }
    let subjects: BTreeSet<_> = papers
        .iter()
        .flat_map(|paper| &paper.questions)
        .filter_map(|question| question.subject.clone())
        .collect();
    let mut totals = BTreeMap::<String, (usize, BTreeSet<i32>)>::new();
    let mut counts = BTreeMap::<(String, String), (usize, BTreeSet<i32>)>::new();
    let mut total = 0;
    let mut classified = 0;
    for paper in &mut papers {
        if let Some(subject) = &filters.subject {
            paper
                .questions
                .retain(|question| question.subject.as_ref() == Some(subject));
        }
        for question in &paper.questions {
            total += 1;
            if let Some(subject) = &question.subject {
                let (subject_total, subject_years) = totals.entry(subject.clone()).or_default();
                *subject_total += 1;
                subject_years.insert(paper.year);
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
            let (subject_total, subject_years) = &totals[&subject];
            TopicSummary {
                subject,
                topic,
                count,
                subject_total: *subject_total,
                trend: trend(subject_years, &years),
                years: years.into_iter().collect(),
                priority: "depois",
            }
        })
        .collect();
    topics.sort_by(|a, b| {
        (b.count * a.subject_total)
            .cmp(&(a.count * b.subject_total))
            .then_with(|| b.count.cmp(&a.count))
            .then(a.topic.cmp(&b.topic))
    });
    let mut ranks = BTreeMap::new();
    for topic in &mut topics {
        let rank = ranks.entry(&topic.subject).or_insert(0);
        *rank += 1;
        topic.priority = study_priority(*rank);
    }
    PaperReport {
        papers,
        phases: phases.into_iter().collect(),
        subjects: subjects.into_iter().collect(),
        total,
        classified,
        topics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn study_of_uploads_uses_the_selected_phase_and_total_known_by_subject() {
        let question = |label: &str, subject: Option<&str>, topic: Option<&str>| QuestionAnalysis {
            label: label.into(),
            page: 1,
            statement: "Enunciado de teste".into(),
            subject: subject.map(str::to_owned),
            topic: topic.map(str::to_owned),
        };
        let papers = vec![
            ProjectPaper {
                id: 1,
                title: "Objetiva".into(),
                year: 2026,
                phase: "Objetiva".into(),
                format: "txt".into(),
                source_url: None,
                questions: vec![
                    question("01", Some("Matemática"), Some("Geometria plana")),
                    question("02", Some("Matemática"), None),
                    question("03", None, None),
                    question("04", Some("História"), Some("República Velha")),
                ],
            },
            ProjectPaper {
                id: 2,
                title: "Discursiva".into(),
                year: 2025,
                phase: "Discursiva".into(),
                format: "txt".into(),
                source_url: None,
                questions: vec![question("01", Some("Matemática"), Some("Funções"))],
            },
        ];
        let study = summarize(
            papers,
            &PaperFilters {
                phase: Some("Objetiva".into()),
                subject: Some("Matemática".into()),
            },
        );
        assert_eq!(study.phases, ["Discursiva", "Objetiva"]);
        assert_eq!(study.subjects, ["História", "Matemática"]);
        assert_eq!((study.total, study.classified), (2, 1));
        assert_eq!(study.papers.len(), 1);
        assert_eq!(study.papers[0].questions.len(), 2);
        assert_eq!(study.topics.len(), 1);
        let topic = &study.topics[0];
        assert_eq!((topic.count, topic.subject_total), (1, 2));
        assert_eq!(topic.years, [2026]);
        assert_eq!((topic.trend, topic.priority), ("insuficiente", "primeiro"));
    }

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
    fn recognizes_fragmented_fuvest_markers_without_counting_instruction_numbers() {
        let text = "1. Instruções\n2. Use caneta\n{ \n0 \n1 \n} \nUse o teorema de Pitágoras.\n\u{000c}{ \n02 \n} \nOutro enunciado.".as_bytes();
        let (_, questions) = analyze(text, "caderno.txt", &[]).unwrap();
        assert_eq!(questions.len(), 2);
        assert_eq!(questions[0].label, "01");
        assert_eq!(questions[0].topic.as_deref(), Some("Geometria plana"));
        assert_eq!(questions[1].page, 2);
    }

    #[test]
    fn extracts_a_question_from_a_pdf_text_layer() {
        use lopdf::{Document, Object, Stream, dictionary};

        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let font_id = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"
        });
        let contents_id = document.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 12 Tf 30 700 Td (Questao 01: Use o teorema de Pitagoras.) Tj ET".to_vec(),
        ));
        let page_id = document.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "Contents" => contents_id,
            "MediaBox" => vec![0.into(), 0.into(), 400.into(), 800.into()],
            "Resources" => dictionary! {"Font" => dictionary! {"F1" => font_id}}
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => vec![Object::Reference(page_id)], "Count" => 1
            }),
        );
        let catalog_id =
            document.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        document.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).unwrap();
        let (format, questions) = analyze(&bytes, "prova.pdf", &[]).unwrap();
        assert_eq!(format, "pdf");
        assert_eq!(questions[0].topic.as_deref(), Some("Geometria plana"));
        assert_eq!(questions[0].page, 1);
    }

    #[test]
    fn normalizes_accents_and_word_boundaries() {
        assert_eq!(normalize("GEOMÉTRIA-plana — 2026"), "geometria plana 2026");
    }
}
