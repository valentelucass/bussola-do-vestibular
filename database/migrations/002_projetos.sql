PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS projects (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    exam_slug TEXT REFERENCES exams(slug) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS project_papers (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    origin TEXT NOT NULL CHECK (origin IN ('enviada', 'oficial')),
    exam_slug TEXT REFERENCES exams(slug) ON DELETE CASCADE,
    source_url TEXT,
    title TEXT NOT NULL,
    year INTEGER NOT NULL CHECK (year BETWEEN 1900 AND 2200),
    phase TEXT NOT NULL,
    format TEXT NOT NULL CHECK (format IN ('pdf', 'txt')),
    fingerprint BLOB NOT NULL,
    payload BLOB NOT NULL,
    questions_json TEXT NOT NULL,
    CHECK (
      (origin = 'enviada' AND exam_slug IS NULL AND source_url IS NULL)
      OR (origin = 'oficial' AND exam_slug IS NOT NULL AND source_url IS NOT NULL)
    )
);

CREATE UNIQUE INDEX IF NOT EXISTS project_uploaded_fingerprint
    ON project_papers(project_id, fingerprint) WHERE origin = 'enviada';
CREATE UNIQUE INDEX IF NOT EXISTS project_official_fingerprint
    ON project_papers(project_id, exam_slug, fingerprint) WHERE origin = 'oficial';
