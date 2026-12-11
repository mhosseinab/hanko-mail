-- Version 14: labels (the design's name for colour categories) as things of their own, so one
-- can be created before any message carries it, renamed and given a colour (E12). A message
-- still lists its labels by name in messages.categories.
CREATE TABLE labels (
  name     TEXT PRIMARY KEY COLLATE NOCASE,
  colour   TEXT NOT NULL DEFAULT 'muted',
  position INTEGER NOT NULL DEFAULT 0,
  -- Listed in the navigation's Labels group. A label made in the label picker is.
  in_nav   INTEGER NOT NULL DEFAULT 1
);
