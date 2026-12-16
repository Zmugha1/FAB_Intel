-- FAB Intel expenses and payments owed (agreement module: payments). Business receipts with the
-- place, who she met and which business it was for, the ones she paid personally and when she was
-- paid back, and one-time payments the business owes with their due dates.
CREATE TABLE IF NOT EXISTS ext_fab_expense (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    spent_on TEXT NOT NULL,
    place TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL,
    category TEXT NOT NULL DEFAULT '',
    business TEXT NOT NULL DEFAULT '',
    met_with TEXT NOT NULL DEFAULT '',
    purpose TEXT NOT NULL DEFAULT '',
    paid_personally INTEGER NOT NULL DEFAULT 0,
    repaid_on TEXT NOT NULL DEFAULT '',
    receipt BLOB,
    receipt_mime TEXT NOT NULL DEFAULT '',
    recorded_by TEXT NOT NULL,
    recorded_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_payable (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    payee TEXT NOT NULL,
    what TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL,
    due_on TEXT NOT NULL DEFAULT '',
    paid_on TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '',
    recorded_by TEXT NOT NULL,
    recorded_at INTEGER NOT NULL
);
