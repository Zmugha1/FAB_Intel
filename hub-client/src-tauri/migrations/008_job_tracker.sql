-- FAB Intel job cost tracker in the owner's own columns (her FAB-Job_Costs.xlsx). Extra costs get
-- the column they belong in; a job keeps its decoration type; and the jobs she tracked before FAB
-- Intel come in from her workbook, kept as she entered them.
ALTER TABLE ext_fab_job_cost ADD COLUMN category TEXT NOT NULL DEFAULT 'additional';
ALTER TABLE ext_fab_job ADD COLUMN decoration_type TEXT NOT NULL DEFAULT '';

CREATE TABLE IF NOT EXISTS ext_fab_job_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_no TEXT NOT NULL UNIQUE,
    order_date TEXT NOT NULL DEFAULT '',
    client TEXT NOT NULL DEFAULT '',
    total_sale_cents INTEGER,
    sales_tax_cents INTEGER NOT NULL DEFAULT 0,
    shipping_billed_cents INTEGER NOT NULL DEFAULT 0,
    vendor1 TEXT NOT NULL DEFAULT '',
    vendor1_cents INTEGER NOT NULL DEFAULT 0,
    vendor2 TEXT NOT NULL DEFAULT '',
    vendor2_cents INTEGER NOT NULL DEFAULT 0,
    decoration_type TEXT NOT NULL DEFAULT '',
    decoration_cents INTEGER NOT NULL DEFAULT 0,
    digitizing_cents INTEGER NOT NULL DEFAULT 0,
    setup_cents INTEGER NOT NULL DEFAULT 0,
    less_than_min_cents INTEGER NOT NULL DEFAULT 0,
    shipping_cost_cents INTEGER NOT NULL DEFAULT 0,
    additional_cents INTEGER NOT NULL DEFAULT 0,
    fee_notes TEXT NOT NULL DEFAULT '',
    imported_by TEXT NOT NULL DEFAULT '',
    imported_at INTEGER NOT NULL
);
