-- Task state stays inside the same SQLCipher database as the messages.
CREATE TABLE ask_checkpoints (
    token TEXT PRIMARY KEY,
    saved_at INTEGER NOT NULL,
    preview BLOB NOT NULL,
    work BLOB NOT NULL
);

-- A question can span accounts. Never retain their evidence after removal.
CREATE TRIGGER forget_ask_progress AFTER DELETE ON accounts
BEGIN
    DELETE FROM ask_checkpoints;
END;
