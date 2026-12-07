-- An idea can have many lessons, the way a project has many chats: a lesson is a chat named by the
-- idea it teaches, and starting a new one keeps the old ones to go back to. The lesson in use is the
-- one written in last.
ALTER TABLE chats ADD COLUMN lesson TEXT;

-- Each idea's existing lesson becomes its first lesson.
INSERT INTO chats (id, project_id, lesson, created_at, updated_at)
SELECT lower(hex(randomblob(16))), project_id, lesson, MIN(created_at), MAX(created_at)
FROM messages
WHERE lesson IS NOT NULL
GROUP BY project_id, lesson;

UPDATE messages
SET chat_id = (SELECT chats.id FROM chats
               WHERE chats.project_id IS messages.project_id AND chats.lesson = messages.lesson)
WHERE lesson IS NOT NULL;

DROP INDEX chats_by_project;
CREATE INDEX chats_by_place ON chats (project_id, lesson, updated_at);
