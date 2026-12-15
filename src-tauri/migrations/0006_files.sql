-- The text of attached files, so that a search finds a message by what is in its files.

-- What became of a file: NULL = not looked at yet, 'waiting' = its text is still to be read,
-- 'nothing' = it carries nothing to read, or what reading it gave (see extract::Status).
ALTER TABLE attachments ADD COLUMN text_status TEXT;
-- How often its message was downloaded again for it.
ALTER TABLE attachments ADD COLUMN text_tries INTEGER NOT NULL DEFAULT 0;
CREATE INDEX attachments_to_read ON attachments (message_id) WHERE text_status = 'waiting' OR text_tries > 0;
CREATE INDEX attachments_unseen ON attachments (id) WHERE text_status IS NULL;

-- One row for each page, sheet or whole file. The id is the message's id times 2^20 plus a number
-- within the message, so that the files of a range of messages are a range of ids.
CREATE TABLE file_text (
  id            INTEGER PRIMARY KEY,
  attachment_id INTEGER NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
  page          INTEGER,
  text          TEXT NOT NULL
);
CREATE INDEX file_text_by_attachment ON file_text (attachment_id);

-- The file's name stands with its first row only. rowid = file_text.id.
CREATE VIRTUAL TABLE file_index USING fts5(
  name, text, content = '', contentless_delete = 1, tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER file_text_delete_index AFTER DELETE ON file_text BEGIN
  DELETE FROM file_index WHERE rowid = old.id;
END;

-- A message whose text is dropped loses the text of its files too.
CREATE TRIGGER bodies_delete_files AFTER DELETE ON bodies BEGIN
  DELETE FROM file_text WHERE attachment_id IN (SELECT id FROM attachments WHERE message_id = old.message_id);
  UPDATE attachments SET text_status = 'waiting'
   WHERE message_id = old.message_id AND text_status IN ('read', 'partial');
END;

-- What was downloaded again for files on one day, so that a restart does not start the day anew.
-- stopped: 0 = no, 1 = the day's limit is reached, 2 = the server asked to wait.
CREATE TABLE file_budget (
  account_id INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
  day        TEXT NOT NULL,
  bytes      INTEGER NOT NULL,
  stopped    INTEGER NOT NULL DEFAULT 0
);
