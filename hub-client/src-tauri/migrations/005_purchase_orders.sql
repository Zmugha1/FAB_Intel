-- FAB Intel purchase orders (client part ext.orders). One per vendor, numbered after the Hub
-- invoice it comes from (INV-0001-PO1). A vendor sees cost, never the customer's price. Each line
-- remembers which invoice line it came from, so job cost knows what a purchase order covers.
CREATE TABLE IF NOT EXISTS ext_fab_purchase_order (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    number TEXT NOT NULL UNIQUE,
    invoice_id INTEGER NOT NULL,
    invoice_number TEXT NOT NULL,
    vendor TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft',
    ship_to TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_po_line (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    po_id INTEGER NOT NULL REFERENCES ext_fab_purchase_order(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    label TEXT NOT NULL,
    qty REAL NOT NULL,
    unit_cost_cents INTEGER NOT NULL,
    invoice_line INTEGER NOT NULL
);
