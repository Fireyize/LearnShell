-- The names of the files the learner attached to a message, as a JSON array. The files themselves
-- stay on the computer where the agent reads them.
ALTER TABLE messages ADD COLUMN files TEXT NOT NULL DEFAULT '[]';
