-- FAB Intel decoration pricing (client part ext.decoration), from a decorator's price list. Run charges per piece by quantity
-- break and level (colors for print, thousands of stitches for embroidery), and the fees that
-- quotes forget: setup per location or color, digitizing, color change, less than minimum,
-- artwork and rush. Cost and price both kept, in cents.
CREATE TABLE IF NOT EXISTS ext_fab_decorator (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    notes TEXT NOT NULL DEFAULT '',
    list_date TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_deco_method (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    decorator_id INTEGER NOT NULL REFERENCES ext_fab_decorator(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    level_kind TEXT NOT NULL DEFAULT 'none',
    minimum_qty INTEGER NOT NULL DEFAULT 0,
    setup_cost_cents INTEGER NOT NULL DEFAULT 0,
    setup_price_cents INTEGER NOT NULL DEFAULT 0,
    setup_per TEXT NOT NULL DEFAULT 'location',
    digitizing_cost_cents INTEGER NOT NULL DEFAULT 0,
    digitizing_price_cents INTEGER NOT NULL DEFAULT 0,
    color_change_cost_cents INTEGER NOT NULL DEFAULT 0,
    color_change_price_cents INTEGER NOT NULL DEFAULT 0,
    ltm_cost_cents INTEGER NOT NULL DEFAULT 0,
    ltm_price_cents INTEGER NOT NULL DEFAULT 0,
    artwork_price_cents INTEGER NOT NULL DEFAULT 0,
    rush_percent REAL NOT NULL DEFAULT 0,
    UNIQUE (decorator_id, name)
);

CREATE TABLE IF NOT EXISTS ext_fab_deco_run (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    method_id INTEGER NOT NULL REFERENCES ext_fab_deco_method(id) ON DELETE CASCADE,
    qty_from INTEGER NOT NULL,
    level_up_to INTEGER NOT NULL DEFAULT 0,
    cost_cents INTEGER NOT NULL,
    price_cents INTEGER NOT NULL DEFAULT 0
);
