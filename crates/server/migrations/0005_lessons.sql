-- A lesson's messages sit with the chats: a message with a lesson belongs to that lesson in its
-- project, not to the project's chat. The lesson is named by the idea it teaches.
ALTER TABLE messages ADD COLUMN lesson TEXT;

CREATE INDEX messages_by_lesson ON messages (project_id, lesson, created_at);
