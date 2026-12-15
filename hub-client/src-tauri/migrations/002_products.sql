-- FAB Intel products (client part ext.products). Products a distributor sells: the supplier's price breaks by quantity, the minimum,
-- what a customer may see about the product, apparel sizes with their upcharges and colors,
-- and collections (bundles sold at one price). Supplier, item number and cost stay internal.
CREATE TABLE IF NOT EXISTS ext_fab_product (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT '',
    supplier TEXT NOT NULL DEFAULT '',
    supplier_item TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    imprint TEXT NOT NULL DEFAULT '',
    production_days INTEGER,
    ships_from TEXT NOT NULL DEFAULT '',
    made_in_usa INTEGER NOT NULL DEFAULT 0,
    safety TEXT NOT NULL DEFAULT '',
    minimum_qty INTEGER NOT NULL DEFAULT 0,
    closeout INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_product_break (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    product_id INTEGER NOT NULL REFERENCES ext_fab_product(id) ON DELETE CASCADE,
    qty_from INTEGER NOT NULL,
    net_cents INTEGER NOT NULL,
    retail_cents INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS ext_fab_product_size (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    product_id INTEGER NOT NULL REFERENCES ext_fab_product(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    size TEXT NOT NULL,
    upcharge_cost_cents INTEGER NOT NULL DEFAULT 0,
    upcharge_price_cents INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS ext_fab_product_color (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    product_id INTEGER NOT NULL REFERENCES ext_fab_product(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    color TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_collection (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    price_cents INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_collection_item (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    collection_id INTEGER NOT NULL REFERENCES ext_fab_collection(id) ON DELETE CASCADE,
    product_id INTEGER NOT NULL REFERENCES ext_fab_product(id),
    qty INTEGER NOT NULL
);
