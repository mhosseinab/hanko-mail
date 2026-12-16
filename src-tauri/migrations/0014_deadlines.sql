-- Deadlines on messages, kept on this computer. A notice goes once, on the morning of the day.
CREATE TABLE deadlines (
  message_id  INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
  due_at      INTEGER NOT NULL,
  notified    INTEGER NOT NULL DEFAULT 0
);
