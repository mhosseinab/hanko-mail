-- The label list reads the labels messages carry; index only the labelled messages.
CREATE INDEX messages_by_categories ON messages (categories) WHERE categories <> '[]';
