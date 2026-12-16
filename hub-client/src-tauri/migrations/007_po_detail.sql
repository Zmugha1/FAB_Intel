-- FAB Intel purchase orders in the owner's own layout (her PO B290): a vendor directory with each
-- vendor's address and contact lines, and on each order the ship via, FOB, shipping terms, payment,
-- delivery date, remarks, tax, shipping and other amounts, and who authorizes it.
CREATE TABLE IF NOT EXISTS ext_fab_vendor (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    address TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    phone2 TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    customer_no TEXT NOT NULL DEFAULT '',
    ship_via TEXT NOT NULL DEFAULT '',
    fob TEXT NOT NULL DEFAULT '',
    shipping_terms TEXT NOT NULL DEFAULT '',
    payment TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    updated_at INTEGER NOT NULL
);

ALTER TABLE ext_fab_purchase_order ADD COLUMN business_id INTEGER;
ALTER TABLE ext_fab_purchase_order ADD COLUMN ship_via TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_purchase_order ADD COLUMN fob TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_purchase_order ADD COLUMN shipping_terms TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_purchase_order ADD COLUMN payment TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_purchase_order ADD COLUMN delivery_date TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_purchase_order ADD COLUMN remarks TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_purchase_order ADD COLUMN tax_cents INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ext_fab_purchase_order ADD COLUMN shipping_cents INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ext_fab_purchase_order ADD COLUMN other_cents INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ext_fab_purchase_order ADD COLUMN authorized_by TEXT NOT NULL DEFAULT '';

ALTER TABLE ext_fab_po_line ADD COLUMN item_no TEXT NOT NULL DEFAULT '';
ALTER TABLE ext_fab_po_line ADD COLUMN description TEXT NOT NULL DEFAULT '';
