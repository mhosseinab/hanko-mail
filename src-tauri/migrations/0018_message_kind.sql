-- What kind of mail a message is: 'newsletter', 'notice' or 'person', by the rule of db/kinds.rs
-- (a List-Unsubscribe header, an automatic sender, Focused). Newsletters and Notifications list
-- it as views of their own. Set on arrival; mail stored before is given its kind here.
ALTER TABLE messages ADD COLUMN kind TEXT;
UPDATE messages SET kind = 'notice' WHERE lower(from_address) GLOB 'noreply*' OR lower(from_address) GLOB 'no-reply*'
  OR lower(from_address) GLOB 'no_reply*' OR lower(from_address) GLOB 'donotreply*' OR lower(from_address) GLOB 'do-not-reply*'
  OR lower(from_address) GLOB 'notification*' OR lower(from_address) GLOB 'notify*' OR lower(from_address) GLOB 'alert*'
  OR lower(from_address) GLOB 'mailer-daemon*' OR lower(from_address) GLOB 'billing*' OR lower(from_address) GLOB 'receipt*'
  OR lower(from_address) GLOB 'invoice*' OR lower(from_address) GLOB 'security*' OR lower(from_address) GLOB 'account*'
  OR lower(from_address) GLOB 'order*' OR lower(from_address) GLOB 'postmaster*';
UPDATE messages SET kind = 'newsletter' WHERE kind IS NULL AND unsubscribe != '';
UPDATE messages SET kind = CASE WHEN focused = 0 THEN 'notice' ELSE 'person' END WHERE kind IS NULL;
CREATE INDEX messages_kind ON messages(kind) WHERE kind != 'person';
