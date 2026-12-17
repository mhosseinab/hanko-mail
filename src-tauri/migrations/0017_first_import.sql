-- Whether a folder's first import completed: until it has, what arrives is old mail, not new
-- mail (no Screener, no notices, no suggestions). Folders synced before count as imported.
ALTER TABLE folders ADD COLUMN imported INTEGER NOT NULL DEFAULT 0;
UPDATE folders SET imported = 1
  WHERE uid_validity IS NOT NULL OR EXISTS (SELECT 1 FROM message_folders mf WHERE mf.folder_id = folders.id);
