-- Chat messages. Without a project, a message belongs to the general chat; a project's own chat
-- goes when the project goes.
CREATE TABLE messages (
    id         TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects (id) ON DELETE CASCADE,
    author     TEXT NOT NULL CHECK (author IN ('you', 'agent')),
    text       TEXT NOT NULL,
    -- Which agent and model wrote an agent's message, for example claudeCode and opus.
    agent      TEXT NOT NULL DEFAULT '',
    model      TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX messages_by_chat ON messages (project_id, created_at);
