-- Categories used to stay on this device. Send the ones already set to the
-- server once, so the first sync after this does not overwrite them.
INSERT INTO pending_ops (account_id, kind, payload)
SELECT m.account_id, 'graph-categories', json_object('id', m.id)
  FROM messages m JOIN accounts a ON a.id = m.account_id
 WHERE m.categories <> '[]'
   AND json_extract(a.settings, '$.oauth')
   AND json_extract(a.settings, '$.provider') = 'microsoft';

INSERT INTO pending_ops (account_id, kind, payload)
SELECT m.account_id, 'gmail-labels', json_object('id', m.id, 'srcPath', f.path, 'uid', mf.uid)
  FROM messages m
  JOIN accounts a ON a.id = m.account_id
  JOIN message_folders mf ON mf.rowid = (SELECT rowid FROM message_folders
                                         WHERE message_id = m.id AND uid IS NOT NULL
                                         ORDER BY rowid LIMIT 1)
  JOIN folders f ON f.id = mf.folder_id
 WHERE a.kind = 'gmail' AND m.categories <> '[]';
