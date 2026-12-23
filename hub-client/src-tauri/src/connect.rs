//! Her connected apps on one owner-only page: email (Titan, Gmail), Stripe, Square, UPS tracking
//! and synced folders. Each connection keeps its settings here and its password or key as a Hub
//! secret named conn.<id>, encrypted on this computer. Nothing is sent anywhere but the app itself.
//! Every save, test, sync and removal is logged on the page and in the Hub's audit log.

use rusqlite::{params, Connection as Db, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::cmd::{arg, opt, Ctx};

pub const PART: &str = "ext.connect";
pub const PAGE: &str = "ext.connect.board";
pub const MAIL_PAGE: &str = "ext.connect.mail";
pub const BACKUP_PAGE: &str = "ext.connect.backups";
pub const PAY_PAGE: &str = "ext.connect.payments";
pub const MIGRATION: &str = include_str!("../migrations/014_connections.sql");

pub const KINDS: &[&str] = &["email", "stripe", "square", "ups", "folder"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub imap_host: String,
    #[serde(default)]
    pub imap_port: u16,
    #[serde(default)]
    pub smtp_host: String,
    #[serde(default)]
    pub smtp_port: u16,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub purpose: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conn {
    pub id: i64,
    pub kind: String,
    pub label: String,
    pub settings: Settings,
    pub last_run: Option<i64>,
    pub last_result: String,
    pub last_ok: bool,
}

/// Mail servers she uses, filled in when she picks one.
pub fn presets() -> Value {
    json!([
        { "id": "titan", "label": "Titan (GoDaddy business email)", "imapHost": "imap.titan.email", "imapPort": 993, "smtpHost": "smtp.titan.email", "smtpPort": 465 },
        { "id": "gmail", "label": "Gmail (needs an app password)", "imapHost": "imap.gmail.com", "imapPort": 993, "smtpHost": "smtp.gmail.com", "smtpPort": 465 },
    ])
}

pub fn secret_name(id: i64) -> String {
    format!("conn.{id}")
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Conn> {
    let settings: String = r.get(3)?;
    Ok(Conn {
        id: r.get(0)?,
        kind: r.get(1)?,
        label: r.get(2)?,
        settings: serde_json::from_str(&settings).unwrap_or_default(),
        last_run: r.get(4)?,
        last_result: r.get(5)?,
        last_ok: r.get::<_, i64>(6)? == 1,
    })
}

const SELECT: &str = "SELECT id, kind, label, settings, last_run, last_result, last_ok FROM ext_fab_connection";

pub fn list(conn: &Db) -> Result<Vec<Conn>, String> {
    let mut statement = conn.prepare(&format!("{SELECT} ORDER BY kind, label")).map_err(|e| e.to_string())?;
    let rows = statement.query_map([], row).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn get(conn: &Db, id: i64) -> Result<Conn, String> {
    conn.query_row(&format!("{SELECT} WHERE id = ?1"), params![id], row).optional().map_err(|e| e.to_string())?.ok_or_else(|| "That connection is not in the list.".to_owned())
}

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() < 200 && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Checks what each kind needs before anything is saved.
pub fn check(kind: &str, label: &str, settings: &Settings) -> Result<(), String> {
    if !KINDS.contains(&kind) {
        return Err("Pick email, Stripe, Square, UPS or a folder.".to_owned());
    }
    if label.trim().is_empty() || label.len() > 80 {
        return Err("Give the connection a short name, such as FAB Gmail.".to_owned());
    }
    match kind {
        "email" => {
            if !settings.address.contains('@') || settings.address.contains(char::is_whitespace) {
                return Err("Enter the full email address.".to_owned());
            }
            if !valid_host(&settings.imap_host) || !valid_host(&settings.smtp_host) {
                return Err("Pick Titan or Gmail, or enter the mail server names.".to_owned());
            }
            if settings.imap_port == 0 || settings.smtp_port == 0 {
                return Err("Enter the mail server ports (993 and 465).".to_owned());
            }
        }
        "ups" => {
            if settings.client_id.trim().len() < 10 {
                return Err("Enter the Client ID from your UPS developer app.".to_owned());
            }
            let account = settings.account.trim();
            if account.len() != 6 || !account.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err("Enter your 6-character UPS account number.".to_owned());
            }
        }
        "folder" => {
            let path = std::path::Path::new(settings.path.trim());
            if !path.is_absolute() || !path.is_dir() {
                return Err("Pick a folder that exists on this computer, such as your Google Drive folder.".to_owned());
            }
        }
        _ => {}
    }
    Ok(())
}

/// What a key or password must look like for each kind. Stripe takes only a restricted key, so the
/// app can read payments and never charge, refund or change anything.
pub fn check_secret(kind: &str, secret: &str) -> Result<(), String> {
    let secret = secret.trim();
    if secret.is_empty() || secret.len() > 4096 {
        return Err("Enter the password or key.".to_owned());
    }
    match kind {
        "stripe" if !secret.starts_with("rk_") => Err("Use a Stripe restricted key with Charges set to Read. It starts with rk_. A secret key (sk_) can move money and is refused.".to_owned()),
        "stripe" | "square" | "ups" if secret.contains(char::is_whitespace) => Err("A key has no spaces. Copy it again.".to_owned()),
        "folder" => Err("A folder needs no password.".to_owned()),
        _ => Ok(()),
    }
}

pub fn save(conn: &Db, id: Option<i64>, kind: &str, label: &str, settings: &Settings, who: &str, now: i64) -> Result<i64, String> {
    check(kind, label, settings)?;
    let text = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    match id {
        Some(id) => {
            let before = get(conn, id)?;
            if before.kind != kind {
                return Err("A connection keeps its kind. Remove it and add a new one.".to_owned());
            }
            conn.execute("UPDATE ext_fab_connection SET label = ?2, settings = ?3 WHERE id = ?1", params![id, label.trim(), text]).map_err(|e| e.to_string())?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO ext_fab_connection (kind, label, settings, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![kind, label.trim(), text, who, now],
            )
            .map_err(|e| e.to_string())?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn note(conn: &Db, id: i64, ok: bool, outcome: &str, now: i64) -> Result<(), String> {
    conn.execute("UPDATE ext_fab_connection SET last_run = ?2, last_result = ?3, last_ok = ?4 WHERE id = ?1", params![id, now, outcome, ok as i64]).map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO ext_fab_connection_log (connection_id, at, ok, outcome) VALUES (?1, ?2, ?3, ?4)", params![id, now, ok as i64, outcome]).map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM ext_fab_connection_log WHERE id NOT IN (SELECT id FROM ext_fab_connection_log ORDER BY id DESC LIMIT 500)", []).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn log(conn: &Db, limit: i64) -> Result<Vec<Value>, String> {
    let mut statement = conn
        .prepare("SELECT l.at, l.ok, l.outcome, COALESCE(c.label, '(removed)') FROM ext_fab_connection_log l LEFT JOIN ext_fab_connection c ON c.id = l.connection_id ORDER BY l.id DESC LIMIT ?1")
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![limit], |r| Ok(json!({ "at": r.get::<_, i64>(0)?, "ok": r.get::<_, i64>(1)? == 1, "outcome": r.get::<_, String>(2)?, "label": r.get::<_, String>(3)? })))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn remove(conn: &Db, id: i64) -> Result<(), String> {
    get(conn, id)?;
    conn.execute("DELETE FROM ext_fab_connection WHERE id = ?1", params![id]).map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM ext_fab_folder_file WHERE connection_id = ?1", params![id]).map_err(|e| e.to_string())?;
    Ok(())
}

/// The telemetry key for a connection (Hub contract 5k).
pub fn health_key(id: i64) -> String {
    format!("fab.connection.{id}")
}

/// Tells the Hub's telemetry page whether this connection works. Status and a short reason only.
/// A failed report never stops the work.
pub fn report_health(ctx: &Ctx, c: &Conn, ok: bool, text: &str) {
    let reason: String = if ok { String::new() } else { text.chars().take(120).collect() };
    let _ = ctx.report_health(&health_key(c.id), &c.label, ok, &reason);
}

pub fn require_owner(ctx: &Ctx) -> Result<(), String> {
    let owner = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    match &ctx.user {
        Some(user) if user.role != owner => Err("Connections are the owner's.".to_owned()),
        _ => Ok(()),
    }
}

pub fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned())
}

fn board(ctx: &Ctx) -> Result<Value, String> {
    let mut rows = Vec::new();
    for c in list(ctx.conn)? {
        let secret = if c.kind == "folder" { json!({ "stored": true, "prefix": null }) } else { serde_json::to_value(ctx.secret_status(&secret_name(c.id))?).map_err(|e| e.to_string())? };
        let mut value = serde_json::to_value(&c).map_err(|e| e.to_string())?;
        value["secret"] = secret;
        rows.push(value);
    }
    Ok(json!({
        "connections": rows,
        "presets": presets(),
        "log": log(ctx.conn, 40)?,
        "newFiles": crate::folders::new_count(ctx.conn)?,
        "paymentsToCheck": crate::payments::waiting_count(ctx.conn)?,
    }))
}

pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    board(ctx)
}

pub fn run_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: Option<i64> = opt(input, "id")?;
    let kind: String = arg(input, "kind")?;
    let label: String = arg(input, "label")?;
    let settings: Settings = opt(input, "settings")?;
    let secret: String = opt(input, "secret")?;
    if id.is_none() && kind != "folder" && secret.trim().is_empty() {
        return Err(match kind.as_str() {
            "email" => "Enter the email password, or the app password for Gmail.",
            "stripe" => "Paste the Stripe restricted key.",
            "square" => "Paste the Square access token.",
            _ => "Paste the Client Secret from your UPS developer app.",
        }
        .to_owned());
    }
    if !secret.trim().is_empty() {
        check_secret(&kind, &secret)?;
    }
    let id = save(ctx.conn, id, &kind, &label, &settings, &who(ctx), ctx.now)?;
    if !secret.trim().is_empty() {
        ctx.save_secret(&secret_name(id), secret.trim())?;
    }
    note(ctx.conn, id, true, "Saved", ctx.now)?;
    ctx.audit("ext.connect.save", &format!("connection:{id}"), &format!("{kind} {}", label.trim()))?;
    board(ctx)
}

pub fn run_remove(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let c = get(ctx.conn, id)?;
    remove(ctx.conn, id)?;
    ctx.delete_secret(&secret_name(id))?;
    let _ = ctx.clear_health(&health_key(id));
    ctx.audit("ext.connect.remove", &format!("connection:{id}"), &format!("{} {}", c.kind, c.label))?;
    board(ctx)
}

fn secret_for(ctx: &Ctx, c: &Conn) -> Result<String, String> {
    if c.kind == "folder" {
        return Ok(String::new());
    }
    ctx.load_secret(&secret_name(c.id))?.ok_or_else(|| "No password or key is saved for this connection. Edit it and enter one.".to_owned())
}

/// Signs in and reads nothing, to show the settings work.
fn test_one(ctx: &Ctx, c: &Conn) -> Result<String, String> {
    let secret = secret_for(ctx, c)?;
    match c.kind.as_str() {
        "email" => crate::mail::test(&crate::mail::LiveImap, &c.settings, &secret),
        "stripe" => crate::payments::stripe_test(&crate::net::Live, &secret),
        "square" => crate::payments::square_test(&crate::net::Live, &secret),
        "ups" => crate::ups::token(&crate::net::Live, &c.settings, &secret).map(|_| "UPS accepted the Client ID and Secret.".to_owned()),
        _ => crate::folders::scan(ctx.conn, c, ctx.now).map(|count| format!("The folder is readable. {count} new files.")),
    }
}

/// Reads what is new from one connection.
fn sync_one(ctx: &Ctx, c: &Conn) -> Result<String, String> {
    let secret = secret_for(ctx, c)?;
    match c.kind.as_str() {
        "email" => crate::mail::sync(ctx.conn, ctx, &crate::mail::LiveImap, c, &secret, ctx.now),
        "stripe" => crate::payments::sync_stripe(ctx.conn, ctx, &crate::net::Live, c, &secret, ctx.now),
        "square" => crate::payments::sync_square(ctx.conn, ctx, &crate::net::Live, c, &secret, ctx.now),
        "ups" => crate::ups::sync(ctx.conn, &crate::net::Live, c, &secret, ctx.now),
        _ => crate::folders::scan(ctx.conn, c, ctx.now).map(|count| format!("{count} new files.")),
    }
}

pub fn run_test(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let c = get(ctx.conn, id)?;
    let result = test_one(ctx, &c);
    let (ok, text) = match &result {
        Ok(text) => (true, format!("Test passed. {text}")),
        Err(error) => (false, format!("Test failed. {error}")),
    };
    note(ctx.conn, id, ok, &text, ctx.now)?;
    report_health(ctx, &c, ok, &text);
    ctx.audit("ext.connect.test", &format!("connection:{id}"), if ok { "passed" } else { "failed" })?;
    let mut out = board(ctx)?;
    out["result"] = json!({ "ok": ok, "text": text });
    Ok(out)
}

/// Syncs one connection, or every one when no id is given. A failure on one does not stop the rest.
pub fn run_sync(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: Option<i64> = opt(input, "id")?;
    let targets = match id {
        Some(id) => vec![get(ctx.conn, id)?],
        None => list(ctx.conn)?,
    };
    let mut results = Vec::new();
    for c in targets {
        let (ok, text) = match sync_one(ctx, &c) {
            Ok(text) => (true, text),
            Err(error) => (false, error),
        };
        note(ctx.conn, c.id, ok, &text, ctx.now)?;
        report_health(ctx, &c, ok, &text);
        ctx.audit("ext.connect.sync", &format!("connection:{}", c.id), &text)?;
        results.push(json!({ "label": c.label, "ok": ok, "text": text }));
    }
    let mut out = board(ctx)?;
    out["results"] = json!(results);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::test_db;

    fn email() -> Settings {
        Settings { address: "orders@example.com".to_owned(), imap_host: "imap.titan.email".to_owned(), imap_port: 993, smtp_host: "smtp.titan.email".to_owned(), smtp_port: 465, ..Default::default() }
    }

    #[test]
    fn a_connection_is_checked_saved_noted_and_removed() {
        let conn = test_db();
        assert!(save(&conn, None, "fax", "x", &email(), "o", 1).is_err());
        assert!(save(&conn, None, "email", "", &email(), "o", 1).unwrap_err().contains("short name"));
        let mut bad = email();
        bad.imap_host = "imap titan".to_owned();
        assert!(save(&conn, None, "email", "Titan", &bad, "o", 1).is_err());
        let id = save(&conn, None, "email", "Titan", &email(), "o", 1).unwrap();
        assert!(save(&conn, Some(id), "stripe", "Titan", &email(), "o", 2).unwrap_err().contains("keeps its kind"));
        note(&conn, id, false, "Test failed. Wrong password.", 3).unwrap();
        let c = get(&conn, id).unwrap();
        assert_eq!((c.last_run, c.last_ok, c.settings.imap_port), (Some(3), false, 993));
        assert_eq!(log(&conn, 10).unwrap()[0]["outcome"], "Test failed. Wrong password.");
        remove(&conn, id).unwrap();
        assert!(list(&conn).unwrap().is_empty());
        assert_eq!(log(&conn, 10).unwrap()[0]["label"], "(removed)");
    }

    #[test]
    fn stripe_takes_only_a_restricted_key_and_ups_its_account() {
        assert!(check_secret("stripe", "sk_live_abc").unwrap_err().contains("restricted"));
        assert!(check_secret("stripe", "rk_live_abc").is_ok());
        assert!(check_secret("square", "EAAA abc").is_err());
        assert!(check_secret("email", "pass word ok").is_ok(), "a mail password may hold spaces");
        let ups = Settings { client_id: "ABCDEFGHIJKL".to_owned(), account: "12345".to_owned(), ..Default::default() };
        assert!(check("ups", "UPS", &ups).unwrap_err().contains("6-character"));
        let ups = Settings { account: "A1B2C3".to_owned(), ..ups };
        assert!(check("ups", "UPS", &ups).is_ok());
        let folder = Settings { path: "relative/folder".to_owned(), ..Default::default() };
        assert!(check("folder", "Drive", &folder).is_err());
        let dir = tempfile::tempdir().unwrap();
        let folder = Settings { path: dir.path().to_string_lossy().into_owned(), ..Default::default() };
        assert!(check("folder", "Drive", &folder).is_ok());
    }
}
