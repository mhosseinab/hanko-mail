-- Search by meaning: whether it is on, the models that were chosen, and the vectors they made.
CREATE TABLE meaning (
  one           INTEGER PRIMARY KEY CHECK (one = 1),
  is_on         INTEGER NOT NULL DEFAULT 0
);
INSERT INTO meaning (one) VALUES (1);

-- The first row is the index in use. A second one is being built to take its place.
CREATE TABLE meaning_indexes (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  model         TEXT NOT NULL,               -- 'basic', 'standard', 'advanced' or 'server'
  revision      TEXT NOT NULL DEFAULT '',    -- of a model on this computer
  address       TEXT NOT NULL DEFAULT '',    -- of a server
  server_model  TEXT NOT NULL DEFAULT '',
  agreed        TEXT NOT NULL DEFAULT '',    -- the address the user agreed to
  files_agreed  INTEGER NOT NULL DEFAULT 0,  -- and whether to send it attached files too
  may_download  INTEGER NOT NULL DEFAULT 0,  -- the user agreed to the download of the model
  length        INTEGER,                     -- how many numbers a vector has, known from the first on
  complete      INTEGER NOT NULL DEFAULT 0
);

-- The messages an index is through with.
-- Neither this table nor the next has a cascade from meaning_indexes: to delete all rows of an index
-- at once would hold the database for seconds. Those of a deleted index are never read, its id is
-- never used again, and they are deleted in parts after it (sweep_meaning).
CREATE TABLE meaning_done (
  index_id      INTEGER NOT NULL,
  message_id    INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  files         INTEGER NOT NULL,            -- 1 when the text of its attached files is in it
  held          INTEGER NOT NULL,            -- 1 when it may not be sent, so it has no vector
  PRIMARY KEY (index_id, message_id)
) WITHOUT ROWID;
CREATE INDEX meaning_done_by_message ON meaning_done (message_id);

-- One passage in each row: where it stands in its text, and its vector, a signed byte per number.
CREATE TABLE meaning_vectors (
  id            INTEGER PRIMARY KEY,
  index_id      INTEGER NOT NULL,
  message_id    INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  file_text_id  INTEGER REFERENCES file_text(id) ON DELETE CASCADE,  -- NULL for the message itself
  starts        INTEGER NOT NULL,
  ends          INTEGER NOT NULL,
  vector        BLOB NOT NULL
);
CREATE INDEX meaning_vectors_by_index ON meaning_vectors (index_id);
CREATE INDEX meaning_vectors_by_message ON meaning_vectors (message_id);
CREATE INDEX meaning_vectors_by_file ON meaning_vectors (file_text_id);

-- Which messages have their text here, without a look at the long texts: ten times as fast when all
-- messages are counted.
CREATE INDEX bodies_by_message ON bodies (message_id);

-- What was sent to a server on a day, for its one line in the list of requests.
CREATE TABLE meaning_sent (
  day           TEXT NOT NULL,
  host          TEXT NOT NULL,
  request_id    INTEGER NOT NULL REFERENCES ai_requests(id) ON DELETE CASCADE,
  passages      INTEGER NOT NULL DEFAULT 0,
  questions     INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (day, host)
);
CREATE INDEX meaning_sent_by_request ON meaning_sent (request_id);

-- A vector never outlives the text it was made from. (A replaced body fires only the first one.)
CREATE TRIGGER meaning_body_new AFTER INSERT ON bodies BEGIN
  DELETE FROM meaning_vectors WHERE message_id = new.message_id;
  DELETE FROM meaning_done WHERE message_id = new.message_id;
END;
CREATE TRIGGER meaning_body_changed AFTER UPDATE OF plain ON bodies BEGIN
  DELETE FROM meaning_vectors WHERE message_id = new.message_id;
  DELETE FROM meaning_done WHERE message_id = new.message_id;
END;
CREATE TRIGGER meaning_body_gone AFTER DELETE ON bodies BEGIN
  DELETE FROM meaning_vectors WHERE message_id = old.message_id;
  DELETE FROM meaning_done WHERE message_id = old.message_id;
END;
-- The text of an attached file arrives after the message: its passages are added to the others.
CREATE TRIGGER meaning_file_new AFTER INSERT ON file_text BEGIN
  DELETE FROM meaning_done WHERE message_id = (SELECT message_id FROM attachments WHERE id = new.attachment_id);
END;
