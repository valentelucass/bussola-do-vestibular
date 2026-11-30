use regex::Regex;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::LazyLock,
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::super::models::{
    PaperFilters, PaperReport, ProjectPaper, QuestionAnalysis, TopicSummary,
};
use super::pdf_layout::positioned_text;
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
static EXPLICIT_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^\s*(?:quest[aã]o|q\s*)\s*(?:n[º°o.]?\.?\s*)?[a-z]?\d{1,3}\b")
        .expect("título numerado")
});
static ESSAY_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(proposta de )?reda[cç][aã]o:?$").expect("título da redação")
});

// A identificação só vale para os bytes do caderno publicado pela banca.
const VERIFIED_PAPERS: &[(&str, &str, &str)] = &[(
    "cb2b78837bdf71cb91c54fb9c993bbdaf4e5db134785c7a89ace615776c05dbf",
    "puc-sp",
    "2025-inverno",
)];

pub fn verified_catalog_entry(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if !(1..=MAX_PAPER_BYTES).contains(&bytes.len()) {
        return None;
    }
    let hash = format!("{:x}", Sha256::digest(bytes));
    VERIFIED_PAPERS
        .iter()
        .find(|(value, _, _)| *value == hash)
        .map(|(_, slug, code)| (*slug, *code))
}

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
    analyze_with_catalog(bytes, filename, references, None)
}

pub fn analyze_with_catalog(
    bytes: &[u8],
    filename: &str,
    references: &[RecordedPaper],
    verified: Option<&RecordedPaper>,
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
            .into_iter()
            .map(|(number, page)| {
                let raw: String = document
                    .extract_text_chunks(&[number])
                    .into_iter()
                    .filter_map(Result::ok)
                    .collect();
                let headings = EXPLICIT_MARKER.find_iter(&raw).count();
                let mut lines = raw
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .peekable();
                let mut needs_layout = raw.trim().is_empty() || verified.is_some();
                while let Some(line) = lines.next() {
                    let heading_only = EXPLICIT_MARKER
                        .find(line)
                        .is_some_and(|heading| heading.end() == line.len());
                    if heading_only
                        && lines
                            .peek()
                            .is_none_or(|next| EXPLICIT_MARKER.is_match(next))
                    {
                        needs_layout = true;
                        break;
                    }
                }
                if FRAGMENTED_MARKER.is_match(&raw) || !needs_layout {
                    return raw;
                }
                positioned_text(&document, page)
                    .filter(|text| EXPLICIT_MARKER.find_iter(text).count() >= headings)
                    .unwrap_or(raw)
            })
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
    Ok((
        format.to_owned(),
        extract_questions(&pages, &classifier, verified),
    ))
}

fn extract_questions(
    pages: &[String],
    classifier: &Classifier<'_>,
    verified: Option<&RecordedPaper>,
) -> Vec<QuestionAnalysis> {
    let uses_braces = pages.iter().any(|page| FRAGMENTED_MARKER.is_match(page));
    let explicit = pages
        .iter()
        .map(|page| EXPLICIT_MARKER.find_iter(page).take(2).count())
        .sum::<usize>()
        >= 2;
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let mut current: Option<(String, u32, String, bool)> = None;
    let mut essay_context = None::<String>;
    let mut highest_number = 0;

    let mut save = |question: Option<(String, u32, String, bool)>| {
        if let Some((label, page, statement, essay)) = question {
            let statement: String = statement.trim().chars().take(8000).collect();
            if statement.is_empty() || result.len() >= 250 {
                return;
            }
            let official = verified.and_then(|paper| {
                paper.questions.iter().find(|question| {
                    label.parse::<u32>() == Ok(question.number)
                        || question.label.as_deref() == Some(&label)
                })
            });
            let classification = if essay {
                Some(("Redação", Some("Texto dissertativo-argumentativo")))
            } else if let Some(official) = official {
                Some((official.subject.as_str(), official.topic.as_deref()))
            } else {
                classifier.classify(&statement)
            };
            let (subject, topic) = classification.map_or((None, None), |(subject, topic)| {
                (Some(subject.to_owned()), topic.map(str::to_owned))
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
        let lines: Vec<_> = page
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        for (line_index, line) in lines.iter().copied().enumerate() {
            if explicit
                && (line_index == 0 || line_index + 1 == lines.len())
                && line.parse::<usize>() == Ok(index + 1)
            {
                continue;
            }
            let essay_marker = ESSAY_MARKER.captures(line);
            if !seen.is_empty()
                && essay_marker
                    .as_ref()
                    .is_some_and(|marker| marker.get(1).is_none())
                && essay_context.is_none()
                && !current.as_ref().is_some_and(|item| item.3)
            {
                save(current.take());
                essay_context = Some(String::new());
                continue;
            }
            if !seen.is_empty()
                && essay_marker
                    .as_ref()
                    .is_some_and(|marker| marker.get(1).is_some())
            {
                save(current.take());
                let number = highest_number + 1;
                let label = format!("{number:02}");
                if seen.insert(label.clone()) {
                    let mut statement = essay_context.take().unwrap_or_default();
                    statement.push_str(line);
                    current = Some((label, index as u32 + 1, statement, true));
                }
                continue;
            }
            if let Some(context) = &mut essay_context {
                if QUESTION_HEADING.captures(line).is_none() && context.len() < 4_000 {
                    context.push_str(line);
                    context.push('\n');
                }
                continue;
            }
            if let Some(match_) = QUESTION_HEADING.captures(line).filter(|parts| {
                if uses_braces && parts.get(2).is_none()
                    || explicit && !uses_braces && parts.get(1).is_none()
                {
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
                let raw = match_.iter().skip(1).flatten().next().unwrap().as_str();
                let digits = raw.trim_start_matches(|ch: char| ch.is_ascii_alphabetic());
                let prefix = raw[..raw.len() - digits.len()].to_ascii_uppercase();
                let number: u32 = digits.parse().expect("número validado");
                let label = format!("{prefix}{number:02}");
                if !seen.insert(label.clone()) {
                    continue;
                }
                highest_number = highest_number.max(number);
                save(current.take());
                let statement = line[match_.get(0).unwrap().end()..]
                    .trim_start_matches([':', '.', ' ', ')', '-'])
                    .to_owned();
                current = Some((label, index as u32 + 1, statement, false));
            } else if let Some((_, _, statement, _)) = &mut current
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
        "Português",
        "Gramática",
        &[
            "nucleo do sujeito",
            "voz passiva",
            "classe gramatical",
            "sujeito sintatico",
            "concordancia verbal",
            "conjuncao subordinativa",
        ],
    ),
    (
        "Português",
        "Formação de palavras",
        &[
            "adicao de um prefixo",
            "formacao de palavras",
            "derivacao prefixal",
            "derivacao sufixal",
            "processo de derivacao",
        ],
    ),
    (
        "Português",
        "Coesão e argumentação",
        &[
            "coesao textual",
            "coesao referencial",
            "operador argumentativo",
            "progressao tematica",
            "que relacao a conjuncao",
        ],
    ),
    (
        "Português",
        "Figuras de linguagem",
        &[
            "figura de linguagem",
            "sentido figurado",
            "efeito metaforico",
            "valor conotativo",
        ],
    ),
    (
        "Português",
        "Variação linguística",
        &[
            "variacao linguistica",
            "variedade linguistica",
            "preconceito linguistico",
            "norma padrao",
        ],
    ),
    (
        "Literatura",
        "Escolas literárias",
        &[
            "escola literaria",
            "geracao romantica",
            "movimento modernista",
            "estetica simbolista",
            "estetica barroca",
        ],
    ),
    (
        "Matemática",
        "Geometria plana",
        &[
            "geometria plana",
            "teorema de pitagoras",
            "area do triangulo",
            "area desse triangulo",
            "area de um triangulo",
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
            "valor de f",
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
        "Matemática",
        "Estatística",
        &[
            "media aritmetica",
            "media diaria",
            "desvio padrao",
            "distribuicao de frequencia",
            "mediana dos dados",
        ],
    ),
    (
        "Matemática",
        "Razões e porcentagens",
        &[
            "preco apos o desconto",
            "desconto percentual",
            "taxa percentual",
            "variacao percentual",
            "aumento percentual",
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
            "celula eucariotica",
            "organela produz",
        ],
    ),
    (
        "Biologia",
        "Botânica",
        &[
            "tecido vascular",
            "transporte de seiva",
            "vasos condutores",
            "agua e sais minerais da raiz",
        ],
    ),
    (
        "Biologia",
        "Evolução",
        &[
            "selecao natural",
            "deriva genetica",
            "especiacao",
            "selecao sexual",
            "convergencia evolutiva",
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
            "velocidade constante",
        ],
    ),
    (
        "Física",
        "Dinâmica e equilíbrio",
        &[
            "segunda lei de newton",
            "terceira lei de newton",
            "forca resultante",
            "equilibrio mecanico",
        ],
    ),
    (
        "Física",
        "Ondas e óptica",
        &[
            "comprimento de onda",
            "reflexao total",
            "ondas senoidais",
            "interferencia destrutiva",
            "indice de refracao",
        ],
    ),
    (
        "Física",
        "Termologia e termodinâmica",
        &[
            "capacidade termica",
            "calor especifico",
            "dilatacao termica",
            "maquina termica",
            "entalpia de vaporizacao",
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
            "reacao balanceada",
        ],
    ),
    (
        "Química",
        "Equilíbrio, ácidos e bases",
        &[
            "equilibrio quimico",
            "ph aproximado",
            "reacao de neutralizacao",
            "solucao tampao",
            "constante de equilibrio",
        ],
    ),
    (
        "Química",
        "Eletroquímica",
        &[
            "eletrolise",
            "potencial de reducao",
            "pilha de daniell",
            "ponte salina",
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
            "mapa com escala",
        ],
    ),
    (
        "Geografia",
        "População e urbanização",
        &[
            "conurbacao",
            "exodo rural",
            "segregacao socioespacial",
            "hierarquia urbana",
        ],
    ),
    (
        "Geografia",
        "Clima e vegetação",
        &[
            "amplitude termica",
            "massa de ar",
            "clima semiarido",
            "regime de chuvas",
        ],
    ),
    (
        "Geografia",
        "Relevo e hidrografia",
        &[
            "bacias hidrograficas",
            "divisor de aguas",
            "rede de drenagem",
        ],
    ),
    (
        "Geografia",
        "Geografia ambiental",
        &[
            "manguezais",
            "servicos ecossistemicos",
            "degradacao ambiental",
        ],
    ),
    (
        "História",
        "República Velha",
        &[
            "primeira republica",
            "republica velha",
            "guerra do contestado",
            "revolta da vacina",
        ],
    ),
    (
        "História",
        "Ditadura militar",
        &[
            "ditadura militar",
            "ato institucional",
            "regime militar brasileiro",
        ],
    ),
    (
        "História",
        "Era Vargas",
        &[
            "era vargas",
            "getulio vargas",
            "estado novo",
            "leis do trabalho",
        ],
    ),
    (
        "História",
        "Brasil Colônia",
        &[
            "brasil colonial",
            "brasil colonia",
            "pacto colonial",
            "capitanias hereditarias",
            "grandes engenhos",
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

    fn classify(&self, text: &str) -> Option<(&str, Option<&str>)> {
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
            return best.map(|(subject, topic)| (subject, Some(topic)));
        }

        let normalized = format!(" {normalized} ");
        let mut matches: Vec<_> = TERM_GROUPS
            .iter()
            .filter_map(|(subject, topic, terms)| {
                let hits = terms
                    .iter()
                    .filter(|term| normalized.contains(&format!(" {term} ")))
                    .count();
                (hits > 0).then_some((*subject, *topic, hits))
            })
            .collect();
        matches.sort_by_key(|(_, _, hits)| std::cmp::Reverse(*hits));
        let &(subject, topic, hits) = matches.first()?;
        match matches.get(1) {
            None => Some((subject, Some(topic))),
            Some((_, _, next_hits)) if hits >= next_hits + 2 => Some((subject, Some(topic))),
            Some(_)
                if matches
                    .iter()
                    .all(|(candidate, _, _)| *candidate == subject) =>
            {
                Some((subject, None))
            }
            _ => None,
        }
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
    fn extracts_questions_in_visual_order_even_if_headings_are_painted_first() {
        use lopdf::{Document, Object, Stream, dictionary};

        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let font_id = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"
        });
        let contents_id = document.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 12 Tf 1 0 0 1 30 700 Tm (Questao 01) Tj ET
              BT /F1 12 Tf 1 0 0 1 30 500 Tm (Questao 02) Tj ET
              BT /F1 12 Tf 1 0 0 1 30 680 Tm (Use o teorema de Pitagoras.) Tj ET
              BT /F1 12 Tf 1 0 0 1 30 480 Tm (Identifique o nucleo do sujeito.) Tj ET
              BT /F1 12 Tf 0 1 -1 0 15 690 Tm (Nota lateral) Tj ET"
                .to_vec(),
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
        assert_eq!(questions.len(), 2);
        assert_eq!(questions[0].topic.as_deref(), Some("Geometria plana"));
        assert_eq!(questions[0].page, 1);
        assert_eq!(questions[0].statement, "Use o teorema de Pitagoras.");
        assert_eq!(questions[1].statement, "Identifique o nucleo do sujeito.");
        assert_eq!(questions[1].topic.as_deref(), Some("Gramática"));
    }

    #[test]
    fn extracts_the_essay_and_ignores_repeated_headings_and_numeric_options() {
        let text = "Questão 01\nA)\n10\nCalcule a área de um triângulo.\nQuestão 02\nIdentifique o núcleo do sujeito.\u{000c}Redação\nQuestão 02\nTexto de apoio.\u{000c}PROPOSTA DE REDAÇÃO\nRedija um texto sobre o tema.";
        let (_, questions) = analyze(text.as_bytes(), "prova.txt", &[]).unwrap();
        assert_eq!(
            questions
                .iter()
                .map(|q| q.label.as_str())
                .collect::<Vec<_>>(),
            ["01", "02", "03"]
        );
        assert_eq!(questions[2].subject.as_deref(), Some("Redação"));
        assert_eq!(questions[2].page, 3);
        assert!(questions[2].statement.contains("Texto de apoio."));
    }

    #[test]
    fn normalizes_accents_and_word_boundaries() {
        assert_eq!(normalize("GEOMÉTRIA-plana — 2026"), "geometria plana 2026");
    }
}
