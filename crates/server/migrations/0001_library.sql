-- Categories group projects in the sidebar; position sets their order.
CREATE TABLE categories (
    id       TEXT PRIMARY KEY NOT NULL,
    name     TEXT NOT NULL,
    position INTEGER NOT NULL
) STRICT;

-- A project is one thing being learned. An exam is optional: no exam_date means no exam.
CREATE TABLE projects (
    id             TEXT PRIMARY KEY NOT NULL,
    category_id    TEXT NOT NULL REFERENCES categories (id),
    name           TEXT NOT NULL,
    icon           TEXT NOT NULL,
    color          TEXT NOT NULL,
    goal           TEXT NOT NULL,
    exam_date      TEXT,
    exam_professor TEXT NOT NULL DEFAULT '',
    exam_place     TEXT NOT NULL DEFAULT '',
    exam_format    TEXT NOT NULL DEFAULT '',
    exam_allowed   TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX projects_by_category ON projects (category_id);
