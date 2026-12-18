-- Legacy drafts cannot claim a server copy solely by matching Message-ID.
ALTER TABLE drafts ADD COLUMN owner TEXT;
ALTER TABLE messages ADD COLUMN draft_owner TEXT;
CREATE INDEX draft_owners ON drafts(account_id, owner);
ALTER TABLE folders ADD COLUMN missing_from_list INTEGER NOT NULL DEFAULT 0;

CREATE TABLE draft_files (
    path TEXT PRIMARY KEY,
    draft_id INTEGER NOT NULL REFERENCES drafts(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    bytes BLOB NOT NULL
);
CREATE INDEX draft_file_owner ON draft_files(draft_id);
