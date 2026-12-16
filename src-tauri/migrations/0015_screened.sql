-- Gatekeeper: a first message from someone not yet allowed waits in the Screener instead of the
-- inbox (only while "screen_new_senders" is on). Kept on this computer.
ALTER TABLE messages ADD COLUMN screened INTEGER NOT NULL DEFAULT 0;
CREATE INDEX messages_screened ON messages(screened) WHERE screened = 1;
