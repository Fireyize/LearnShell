-- The ideas a project is made of. An idea's id only has to be unique in its project. Position keeps
-- the order the ideas were given in.
CREATE TABLE ideas (
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    id         TEXT NOT NULL,
    title      TEXT NOT NULL,
    icon       TEXT NOT NULL,
    -- How well the learner holds it, judged from their answers.
    state      TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new', 'fading', 'solid')),
    position   INTEGER NOT NULL,
    PRIMARY KEY (project_id, id)
) STRICT;

-- An idea builds on another idea in the same project: linear functions build on addition.
CREATE TABLE idea_links (
    project_id TEXT NOT NULL,
    idea_id    TEXT NOT NULL,
    builds_on  TEXT NOT NULL,
    PRIMARY KEY (project_id, idea_id, builds_on),
    FOREIGN KEY (project_id, idea_id) REFERENCES ideas (project_id, id) ON DELETE CASCADE,
    FOREIGN KEY (project_id, builds_on) REFERENCES ideas (project_id, id) ON DELETE CASCADE
) STRICT;

-- The idea the learner is working on now, if any.
ALTER TABLE projects ADD COLUMN current_idea TEXT;
