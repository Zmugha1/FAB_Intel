-- FAB Intel owner rules from her STZ answers: her approval on each purchase order before it goes to
-- a vendor; delivery held until the invoice is paid in full unless she releases it with a note; and
-- monthly service contracts with their billing day, notice period and cancellation fee.
ALTER TABLE ext_fab_purchase_order ADD COLUMN approved_by TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_purchase_order ADD COLUMN approved_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ext_fab_delivery ADD COLUMN released_unpaid TEXT NOT NULL DEFAULT '';

CREATE TABLE IF NOT EXISTS ext_fab_contract (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    customer TEXT NOT NULL,
    business TEXT NOT NULL DEFAULT '',
    service TEXT NOT NULL,
    monthly_cents INTEGER NOT NULL,
    bill_day INTEGER NOT NULL DEFAULT 1,
    start_on TEXT NOT NULL,
    notice_days INTEGER NOT NULL DEFAULT 30,
    cancel_fee_pct REAL,
    cancel_requested_on TEXT NOT NULL DEFAULT '',
    ends_on TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_contract_bill (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    contract_id INTEGER NOT NULL,
    month TEXT NOT NULL,
    invoice_number TEXT NOT NULL DEFAULT '',
    billed_on TEXT NOT NULL,
    UNIQUE (contract_id, month)
);
