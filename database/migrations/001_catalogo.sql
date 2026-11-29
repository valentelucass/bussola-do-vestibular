PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS exams (
    slug TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    institution TEXT NOT NULL,
    board TEXT NOT NULL,
    archive_url TEXT NOT NULL,
    note TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS papers (
    id INTEGER PRIMARY KEY,
    exam_slug TEXT NOT NULL REFERENCES exams(slug) ON DELETE CASCADE,
    code TEXT NOT NULL,
    year INTEGER NOT NULL CHECK (year BETWEEN 1900 AND 2200),
    edition TEXT NOT NULL,
    phase TEXT NOT NULL,
    title TEXT NOT NULL,
    source_url TEXT NOT NULL,
    answer_url TEXT,
    expected INTEGER NOT NULL CHECK (expected >= 0),
    UNIQUE (exam_slug, code),
    UNIQUE (exam_slug, source_url)
);

CREATE TABLE IF NOT EXISTS questions (
    paper_id INTEGER NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    number INTEGER NOT NULL CHECK (number > 0),
    page INTEGER NOT NULL CHECK (page > 0),
    subject TEXT NOT NULL,
    topic TEXT,
    statement TEXT NOT NULL,
    answer TEXT,
    answer_url TEXT,
    label TEXT,
    PRIMARY KEY (paper_id, number)
);
