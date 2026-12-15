-- Calendar switched on for an account: one row per account. No row means off, so existing
-- accounts are unchanged. The row goes with its account.
CREATE TABLE calendar_accounts (
  account_id  INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
  source      TEXT NOT NULL CHECK (source IN ('google', 'microsoft', 'caldav')),
  -- The CalDAV calendar home URL, found or typed.
  server      TEXT,
  reminders   INTEGER NOT NULL DEFAULT 1,
  last_synced INTEGER,
  error       TEXT,
  reconnect   INTEGER NOT NULL DEFAULT 0
);
