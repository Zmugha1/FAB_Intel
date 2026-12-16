-- FAB Intel shipping charges from the owner's UPS invoices, one row per tracking number, matched to
-- the job whose delivery carries that tracking number or assigned by hand. Charges on a job count
-- as its Shipping Cost in the job cost tracker.
CREATE TABLE IF NOT EXISTS ext_fab_ups_charge (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tracking TEXT NOT NULL UNIQUE COLLATE NOCASE,
    invoice_no TEXT NOT NULL DEFAULT '',
    invoice_date TEXT NOT NULL DEFAULT '',
    ship_date TEXT NOT NULL DEFAULT '',
    ship_from TEXT NOT NULL DEFAULT '',
    ship_to TEXT NOT NULL DEFAULT '',
    service TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL,
    invoice_id INTEGER,
    imported_by TEXT NOT NULL,
    imported_at INTEGER NOT NULL
);
