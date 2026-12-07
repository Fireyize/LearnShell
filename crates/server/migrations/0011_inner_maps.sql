-- Each idea's inner map: the small steps it's made of, from what the learner already knows up to the
-- idea itself. A step's id only has to be unique in its idea. Position keeps the order given.
CREATE TABLE idea_steps (
    project_id TEXT NOT NULL,
    idea_id    TEXT NOT NULL,
    id         TEXT NOT NULL,
    title      TEXT NOT NULL,
    -- How well the learner holds it, judged from their answers.
    state      TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new', 'fading', 'solid')),
    position   INTEGER NOT NULL,
    PRIMARY KEY (project_id, idea_id, id),
    FOREIGN KEY (project_id, idea_id) REFERENCES ideas (project_id, id) ON DELETE CASCADE
) STRICT;

-- A step builds on another step in the same map.
CREATE TABLE step_links (
    project_id TEXT NOT NULL,
    idea_id    TEXT NOT NULL,
    step_id    TEXT NOT NULL,
    builds_on  TEXT NOT NULL,
    PRIMARY KEY (project_id, idea_id, step_id, builds_on),
    FOREIGN KEY (project_id, idea_id, step_id)
        REFERENCES idea_steps (project_id, idea_id, id) ON DELETE CASCADE,
    FOREIGN KEY (project_id, idea_id, builds_on)
        REFERENCES idea_steps (project_id, idea_id, id) ON DELETE CASCADE
) STRICT;

-- The step of the idea's map the learner is on now, if any.
ALTER TABLE ideas ADD COLUMN current_step TEXT;
