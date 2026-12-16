-- Auto-Drafts: a suggested reply to new mail, kept on this computer only (never a server draft).
-- A row with request_id 0 and no text is new mail waiting for its suggestion.
CREATE TABLE ai_suggestions (
  message_id    INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
  html          TEXT NOT NULL,
  request_id    INTEGER NOT NULL,            -- the ai_requests row; 0 while waiting
  created_at    INTEGER NOT NULL             -- Unix seconds
);
