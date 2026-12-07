-- A project's knowledge base: the material it's learned from, in the order it's best learned in.
-- Each source keeps its text, so every device and agent can read it; the original file, if any,
-- stays on the computer it was added on.
CREATE TABLE sources (
    id         TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    title      TEXT NOT NULL,
    -- What it is, for its icon: pdf, slides, document, image, video, web or notes.
    kind       TEXT NOT NULL CHECK (kind IN ('pdf', 'slides', 'document', 'image', 'video', 'web', 'notes')),
    -- Where it came from: a file name or an address. Empty for notes an agent wrote.
    origin     TEXT NOT NULL DEFAULT '',
    text       TEXT NOT NULL DEFAULT '',
    position   INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

CREATE INDEX sources_by_project ON sources (project_id, position);
