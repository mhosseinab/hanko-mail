-- Calendars and their events, as the provider expanded them: one row of `events` per
-- instance, inside a window the calendar task refreshes. No repeat rules are stored.
-- Timed instances are Unix seconds (UTC) plus the event's IANA zone name when known;
-- all-day instances are dates (YYYY-MM-DD), the end date exclusive, as providers give it.
CREATE TABLE calendars (
  id            INTEGER PRIMARY KEY,
  account_id    INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  remote_id     TEXT NOT NULL,
  name          TEXT NOT NULL DEFAULT '',
  -- An index into the interface's six calendar colour tokens.
  color         INTEGER NOT NULL DEFAULT 0 CHECK (color BETWEEN 0 AND 5),
  read_only     INTEGER NOT NULL DEFAULT 0,
  shown         INTEGER NOT NULL DEFAULT 1,
  can_invite    INTEGER NOT NULL DEFAULT 0,
  -- The provider's sync token, ctag or similar; NULL until the first refresh.
  change_marker TEXT,
  UNIQUE (account_id, remote_id)
);

CREATE TABLE events (
  id            INTEGER PRIMARY KEY,
  calendar_id   INTEGER NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
  remote_id     TEXT NOT NULL,
  -- Tells the instances of one repeating event apart.
  instance_key  TEXT NOT NULL,
  series_id     TEXT,
  title         TEXT NOT NULL DEFAULT '',
  location      TEXT NOT NULL DEFAULT '',
  description   TEXT NOT NULL DEFAULT '',
  description_is_html INTEGER NOT NULL DEFAULT 0,
  start_utc     INTEGER,
  end_utc       INTEGER,
  start_date    TEXT,
  end_date      TEXT,
  zone          TEXT,
  status        TEXT NOT NULL DEFAULT 'confirmed'
                CHECK (status IN ('confirmed', 'tentative', 'cancelled')),
  busy          INTEGER NOT NULL DEFAULT 1,
  private       INTEGER NOT NULL DEFAULT 0,
  organizer     TEXT NOT NULL DEFAULT '',
  my_response   TEXT
                CHECK (my_response IN ('accepted', 'tentative', 'declined', 'needs-action')),
  video_url     TEXT,
  reminder_minutes INTEGER,
  etag          TEXT NOT NULL DEFAULT '',
  -- Exactly one of the two time forms.
  CHECK ((start_utc IS NOT NULL AND end_utc IS NOT NULL AND start_date IS NULL AND end_date IS NULL)
      OR (start_utc IS NULL AND end_utc IS NULL AND start_date IS NOT NULL AND end_date IS NOT NULL)),
  UNIQUE (calendar_id, instance_key)
);

CREATE INDEX events_by_start ON events (calendar_id, start_utc);
CREATE INDEX events_by_date ON events (calendar_id, start_date);

CREATE TABLE attendees (
  event_id      INTEGER NOT NULL REFERENCES events(id) ON DELETE CASCADE,
  address       TEXT NOT NULL,
  name          TEXT NOT NULL DEFAULT '',
  response      TEXT NOT NULL DEFAULT 'needs-action'
                CHECK (response IN ('accepted', 'tentative', 'declined', 'needs-action')),
  organizer     INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX attendees_by_event ON attendees (event_id);
