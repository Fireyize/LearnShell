-- A project, and the general chat, can have many chats: starting a new one keeps the old ones to go
-- back to. The chat in use is the one written in last.
CREATE TABLE chats (
    id         TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects (id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

CREATE INDEX chats_by_project ON chats (project_id, updated_at);

-- A chat's messages belong to their chat; a lesson's have none.
ALTER TABLE messages ADD COLUMN chat_id TEXT REFERENCES chats (id) ON DELETE CASCADE;
-- How many tokens the agent's whole turn took, so the learner sees how big a chat has grown.
ALTER TABLE messages ADD COLUMN tokens INTEGER;

-- Each existing chat becomes the first chat of its project.
INSERT INTO chats (id, project_id, created_at, updated_at)
SELECT lower(hex(randomblob(16))), project_id, MIN(created_at), MAX(created_at)
FROM messages
WHERE lesson IS NULL
GROUP BY project_id;

UPDATE messages
SET chat_id = (SELECT chats.id FROM chats WHERE chats.project_id IS messages.project_id)
WHERE lesson IS NULL;

CREATE INDEX messages_by_chat_id ON messages (chat_id, created_at);
