-- FAB Intel production and delivery (client part ext.production). A job is the work behind one
-- Hub invoice: the step it is on, the in-hands date and every move. Receiving checks each purchase
-- order line as good, short or damaged. A delivery receipt is numbered after the invoice and lists
-- items with no prices. Job cost at close sets what the job really cost beside its price.
CREATE TABLE IF NOT EXISTS ext_fab_job (
    invoice_id INTEGER PRIMARY KEY,
    stage TEXT NOT NULL DEFAULT '',
    in_hands TEXT NOT NULL DEFAULT '',
    closed_at INTEGER,
    closed_by TEXT NOT NULL DEFAULT '',
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_job_event (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    invoice_id INTEGER NOT NULL,
    action TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    who TEXT NOT NULL DEFAULT '',
    at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_po_receipt (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    po_id INTEGER NOT NULL REFERENCES ext_fab_purchase_order(id),
    position INTEGER NOT NULL,
    qty_good REAL NOT NULL DEFAULT 0,
    qty_short REAL NOT NULL DEFAULT 0,
    qty_damaged REAL NOT NULL DEFAULT 0,
    note TEXT NOT NULL DEFAULT '',
    received_on TEXT NOT NULL,
    recorded_by TEXT NOT NULL DEFAULT '',
    recorded_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_delivery (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    number TEXT NOT NULL UNIQUE,
    invoice_id INTEGER NOT NULL,
    delivered_on TEXT NOT NULL,
    how TEXT NOT NULL,
    tracking TEXT NOT NULL DEFAULT '',
    received_by TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    recorded_by TEXT NOT NULL DEFAULT '',
    recorded_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_job_cost (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    invoice_id INTEGER NOT NULL,
    label TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    recorded_by TEXT NOT NULL DEFAULT '',
    recorded_at INTEGER NOT NULL
);
