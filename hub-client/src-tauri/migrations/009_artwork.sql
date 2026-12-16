-- FAB Intel artwork acceptance. The final artwork for a job, the text the customer reads above it,
-- and who accepted it and when. The owner's own standard text is kept once and used on every form.
CREATE TABLE IF NOT EXISTS ext_fab_artwork (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    invoice_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    image_mime TEXT NOT NULL DEFAULT '',
    image BLOB,
    accepted_by TEXT NOT NULL DEFAULT '',
    accepted_on TEXT NOT NULL DEFAULT '',
    recorded_by TEXT NOT NULL,
    recorded_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS ext_fab_artwork_invoice ON ext_fab_artwork (invoice_id);

CREATE TABLE IF NOT EXISTS ext_fab_setting (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_by TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
