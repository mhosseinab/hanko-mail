-- A message deleted here for good while "delete from the server" is off keeps its server
-- copy for good, even if the option is turned on later; its original is dropped either way.
-- A message too large to download is recorded as kept on the server, never asked for again.
ALTER TABLE pop3_messages ADD COLUMN keep_on_server INTEGER NOT NULL DEFAULT 0;
CREATE TRIGGER pop3_message_deleted BEFORE DELETE ON messages BEGIN
  UPDATE pop3_messages SET raw = NULL,
    keep_on_server = NOT coalesce(
      (SELECT json_extract(settings, '$.deleteFromServer') FROM accounts WHERE id = OLD.account_id), 0)
  WHERE message_id = OLD.id;
END;
-- Accounts whose first round finished: only mail after it is announced.
CREATE TABLE pop3_first_rounds (
  account_id INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE
);
