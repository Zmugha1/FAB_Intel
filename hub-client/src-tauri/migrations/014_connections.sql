-- Her connected apps (Connections page). Passwords and keys are never here: each is a Hub
-- secret named conn.<id>, encrypted with the install secret.
CREATE TABLE IF NOT EXISTS ext_fab_connection (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    label TEXT NOT NULL,
    settings TEXT NOT NULL DEFAULT '{}',
    last_run INTEGER,
    last_result TEXT NOT NULL DEFAULT '',
    last_ok INTEGER NOT NULL DEFAULT 0,
    created_by TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ext_fab_connection_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    connection_id INTEGER NOT NULL,
    at INTEGER NOT NULL,
    ok INTEGER NOT NULL,
    outcome TEXT NOT NULL
);

-- Mail read from her inboxes and mail sent from the app. Kept on this computer only.
CREATE TABLE IF NOT EXISTS ext_fab_mail (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    connection_id INTEGER NOT NULL,
    direction TEXT NOT NULL,
    uid INTEGER NOT NULL DEFAULT 0,
    message_id TEXT NOT NULL DEFAULT '',
    from_addr TEXT NOT NULL DEFAULT '',
    from_name TEXT NOT NULL DEFAULT '',
    to_addrs TEXT NOT NULL DEFAULT '',
    subject TEXT NOT NULL DEFAULT '',
    sent_at INTEGER NOT NULL DEFAULT 0,
    body TEXT NOT NULL DEFAULT '',
    attachments TEXT NOT NULL DEFAULT '',
    invoice_id INTEGER,
    matched_by TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS ext_fab_mail_uid ON ext_fab_mail(connection_id, direction, uid, message_id);

-- Payments seen in Stripe or Square. Never card numbers: amount, date, description, payer.
CREATE TABLE IF NOT EXISTS ext_fab_payment_seen (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    connection_id INTEGER NOT NULL,
    source TEXT NOT NULL,
    source_id TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'usd',
    paid_on TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    payer_name TEXT NOT NULL DEFAULT '',
    payer_email TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'new',
    invoice_id INTEGER,
    note TEXT NOT NULL DEFAULT '',
    decided_by TEXT NOT NULL DEFAULT '',
    decided_at INTEGER,
    created_at INTEGER NOT NULL,
    UNIQUE (source, source_id)
);

-- UPS tracking status by tracking number.
CREATE TABLE IF NOT EXISTS ext_fab_tracking (
    tracking TEXT PRIMARY KEY,
    status TEXT NOT NULL DEFAULT '',
    delivered INTEGER NOT NULL DEFAULT 0,
    delivered_on TEXT NOT NULL DEFAULT '',
    last_activity TEXT NOT NULL DEFAULT '',
    checked_at INTEGER NOT NULL
);

-- Files seen in her synced folders (Google Drive for desktop).
CREATE TABLE IF NOT EXISTS ext_fab_folder_file (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    connection_id INTEGER NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'new',
    note TEXT NOT NULL DEFAULT '',
    seen_at INTEGER NOT NULL,
    UNIQUE (connection_id, path)
);

-- Her past purchase orders from her PO sheet, kept as history beside the live ones.
CREATE TABLE IF NOT EXISTS ext_fab_po_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    po_number TEXT NOT NULL DEFAULT '',
    po_date TEXT NOT NULL DEFAULT '',
    vendor TEXT NOT NULL DEFAULT '',
    customer TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    quantity TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT '',
    in_hands TEXT NOT NULL DEFAULT '',
    imported_by TEXT NOT NULL DEFAULT '',
    imported_at INTEGER NOT NULL
);
