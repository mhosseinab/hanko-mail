-- Reusable messages: a name, an optional subject and a body. Fill-ins in the body are
-- <mark>…</mark>, which the composer lets the user Tab between.
CREATE TABLE templates (
  id       INTEGER PRIMARY KEY,
  name     TEXT NOT NULL,
  subject  TEXT NOT NULL DEFAULT '',
  html     TEXT NOT NULL DEFAULT ''
);
