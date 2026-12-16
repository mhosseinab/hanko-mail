-- "Remind me if no reply": a sent message (by its Message-ID) and when to remind. Fired once the
-- time has passed with no reply from anyone else; the Follow up view lists fired ones.
CREATE TABLE follow_ups (
  id          INTEGER PRIMARY KEY,
  account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  message_id  TEXT NOT NULL,
  subject     TEXT NOT NULL DEFAULT '',
  due_at      INTEGER NOT NULL,
  fired       INTEGER NOT NULL DEFAULT 0,
  UNIQUE (account_id, message_id)
);
CREATE INDEX follow_ups_due ON follow_ups(due_at) WHERE fired = 0;
