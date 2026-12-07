-- The sources an idea was built from, which its lessons teach from, in the order given.
CREATE TABLE idea_sources (
    project_id TEXT NOT NULL,
    idea_id    TEXT NOT NULL,
    source_id  TEXT NOT NULL REFERENCES sources (id) ON DELETE CASCADE,
    position   INTEGER NOT NULL,
    PRIMARY KEY (project_id, idea_id, source_id),
    FOREIGN KEY (project_id, idea_id) REFERENCES ideas (project_id, id) ON DELETE CASCADE
) STRICT;

-- Questions on an idea from practice exams, with their format, so lessons practise for exactly
-- those. A question goes with the source it came from.
CREATE TABLE idea_questions (
    project_id TEXT NOT NULL,
    idea_id    TEXT NOT NULL,
    position   INTEGER NOT NULL,
    source_id  TEXT REFERENCES sources (id) ON DELETE CASCADE,
    -- How it's asked, in the exam's words: "multiple choice, one right answer", "short proof".
    format     TEXT NOT NULL,
    text       TEXT NOT NULL,
    PRIMARY KEY (project_id, idea_id, position),
    FOREIGN KEY (project_id, idea_id) REFERENCES ideas (project_id, id) ON DELETE CASCADE
) STRICT;
