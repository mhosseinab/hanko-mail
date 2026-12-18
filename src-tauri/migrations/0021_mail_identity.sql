-- Local identifiers outlive their rows in queued work and open readers.
CREATE TABLE mail_sequences (name TEXT PRIMARY KEY, last_id INTEGER NOT NULL);
INSERT INTO mail_sequences SELECT 'messages', coalesce(max(id),0) FROM messages;
CREATE TRIGGER messages_sequence AFTER INSERT ON messages BEGIN
  UPDATE mail_sequences SET last_id = max(last_id, NEW.id) WHERE name = 'messages';
END;
INSERT INTO mail_sequences SELECT 'pending_ops', coalesce(max(id),0) FROM pending_ops;
CREATE TRIGGER pending_ops_sequence AFTER INSERT ON pending_ops BEGIN
  UPDATE mail_sequences SET last_id = max(last_id, NEW.id) WHERE name = 'pending_ops';
END;
INSERT INTO mail_sequences SELECT 'outbox', coalesce(max(id),0) FROM outbox;
CREATE TRIGGER outbox_sequence AFTER INSERT ON outbox BEGIN
  UPDATE mail_sequences SET last_id = max(last_id, NEW.id) WHERE name = 'outbox';
END;
INSERT INTO mail_sequences SELECT 'drafts', coalesce(max(id),0) FROM drafts;
CREATE TRIGGER drafts_sequence AFTER INSERT ON drafts BEGIN
  UPDATE mail_sequences SET last_id = max(last_id, NEW.id) WHERE name = 'drafts';
END;

-- A submitted item can only be filed, never submitted to SMTP again.
ALTER TABLE outbox ADD COLUMN delivery TEXT NOT NULL DEFAULT 'queued';

-- Edit removes outboxId before cancellation. Only still-hidden copies are disposable.
CREATE TRIGGER outbox_copy_cleanup AFTER DELETE ON outbox BEGIN
  DELETE FROM drafts WHERE account_id=OLD.account_id AND
    CASE WHEN json_valid(content) THEN json_extract(content,'$.outboxId') END=OLD.id;
END;
