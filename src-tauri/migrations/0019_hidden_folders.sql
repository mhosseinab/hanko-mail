-- A folder that is only somewhere to move mail to, never listed or synced: Gmail's All Mail,
-- where archived mail goes (imap.rs, add_all_mail).
ALTER TABLE folders ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
