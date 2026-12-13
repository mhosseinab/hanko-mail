-- Search by meaning was taken out before it was released. A database that a build from before that
-- has opened still holds its tables; in every other there is nothing to remove.
DROP TRIGGER IF EXISTS meaning_body_new;
DROP TRIGGER IF EXISTS meaning_body_changed;
DROP TRIGGER IF EXISTS meaning_body_gone;
DROP TRIGGER IF EXISTS meaning_file_new;
DROP INDEX IF EXISTS bodies_by_message;
DROP TABLE IF EXISTS meaning_sent;
DROP TABLE IF EXISTS meaning_vectors;
DROP TABLE IF EXISTS meaning_done;
DROP TABLE IF EXISTS meaning_indexes;
DROP TABLE IF EXISTS meaning;
DELETE FROM ai_requests WHERE kind = 'meaning';
