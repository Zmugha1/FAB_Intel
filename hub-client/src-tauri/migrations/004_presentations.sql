-- FAB Intel presentations (client part ext.presentations). Products picked for one customer with
-- what the customer may see and the price chosen for them. Not a quote. The customer and the
-- business are the Hub's records, referred to by id.
CREATE TABLE IF NOT EXISTS ext_fab_presentation (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    number TEXT NOT NULL UNIQUE,
    contact_id INTEGER NOT NULL,
    business_id INTEGER,
    title TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_presentation_item (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    presentation_id INTEGER NOT NULL REFERENCES ext_fab_presentation(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    product_id INTEGER NOT NULL REFERENCES ext_fab_product(id),
    qty INTEGER NOT NULL DEFAULT 0,
    price_cents INTEGER NOT NULL DEFAULT 0,
    note TEXT NOT NULL DEFAULT ''
);
