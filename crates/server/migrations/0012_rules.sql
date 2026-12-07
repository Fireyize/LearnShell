-- The learner's standing rules for the agents, added to the prompts the app ships with. A rule is
-- for every agent (`all`) or for one: the general chat, the project chats or the teacher.
CREATE TABLE rules (
    id         TEXT PRIMARY KEY NOT NULL,
    scope      TEXT NOT NULL CHECK (scope IN ('all', 'general', 'project', 'lesson')),
    text       TEXT NOT NULL,
    position   INTEGER NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

-- What the learner did with the rule an agent's message proposed: saved or dismissed it.
ALTER TABLE messages ADD COLUMN rule_state TEXT CHECK (rule_state IN ('saved', 'dismissed'));
