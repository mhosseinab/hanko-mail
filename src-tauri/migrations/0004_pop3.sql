-- POP3: every message downloaded from the server, by the id the server keeps for it (UIDL),
-- so none is downloaded twice, and the original kept here (compressed), since the server
-- copy may be gone when an attachment is opened. on_server is 0 once the server no longer
-- has it; a row is dropped when neither the server nor this computer has the message.
CREATE TABLE pop3_messages (
  account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  uid         TEXT NOT NULL,
  message_id  INTEGER REFERENCES messages(id) ON DELETE SET NULL,
  raw         BLOB,
  on_server   INTEGER NOT NULL DEFAULT 1,
  PRIMARY KEY (account_id, uid)
);
CREATE INDEX pop3_messages_by_message ON pop3_messages (message_id);
