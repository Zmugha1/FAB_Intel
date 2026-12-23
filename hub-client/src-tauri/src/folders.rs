//! Her synced folders. Google Drive for desktop keeps her Drive folders on this computer; FAB Intel
//! watches the ones she picks and lists new or changed files. A spreadsheet is imported in one click
//! as what she says it is (vendor list, UPS invoice, job cost workbook, purchase order sheet). Files
//! are read where they are and never leave the computer. Also her past purchase orders from her PO
//! sheet, kept as history beside the live ones.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

use crate::cmd::{arg, opt, Ctx};
use crate::connect::{require_owner, Conn};
use crate::money::dollars;

const MAX_FILES: usize = 3000;
const MAX_DEPTH: usize = 4;
const MAX_IMPORT_BYTES: u64 = 30 * 1024 * 1024;
pub const IMPORT_AS: &[&str] = &["vendors", "ups", "tracker", "purchase orders"];

fn skip(name: &str) -> bool {
    name.starts_with('.') || name.starts_with("~$") || name.eq_ignore_ascii_case("desktop.ini") || name.ends_with(".tmp") || name.ends_with(".gdoc") || name.ends_with(".gsheet") || name.ends_with(".gslides")
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, u64, i64)>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if skip(&name) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            walk(&entry.path(), depth + 1, out);
        } else if meta.is_file() {
            let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            out.push((entry.path(), meta.len(), modified));
            if out.len() >= MAX_FILES {
                return;
            }
        }
    }
}

/// Lists the folder and marks files new when first seen or changed since. Returns how many.
pub fn scan(conn: &Connection, c: &Conn, now: i64) -> Result<usize, String> {
    let root = Path::new(c.settings.path.trim());
    if !root.is_dir() {
        return Err(format!("The folder {} is not there. Is Google Drive for desktop running?", root.display()));
    }
    let mut files = Vec::new();
    walk(root, 0, &mut files);
    let mut new = 0;
    for (path, size, modified) in files {
        let path = path.to_string_lossy().into_owned();
        let before: Option<(i64, i64)> = conn
            .query_row("SELECT size, modified FROM ext_fab_folder_file WHERE connection_id = ?1 AND path = ?2", params![c.id, path], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(|e| e.to_string())?;
        match before {
            None => {
                conn.execute("INSERT INTO ext_fab_folder_file (connection_id, path, size, modified, seen_at) VALUES (?1, ?2, ?3, ?4, ?5)", params![c.id, path, size as i64, modified, now]).map_err(|e| e.to_string())?;
                new += 1;
            }
            Some((s, m)) if s != size as i64 || m != modified => {
                conn.execute(
                    "UPDATE ext_fab_folder_file SET size = ?3, modified = ?4, status = 'new', note = 'changed', seen_at = ?5 WHERE connection_id = ?1 AND path = ?2",
                    params![c.id, path, size as i64, modified, now],
                )
                .map_err(|e| e.to_string())?;
                new += 1;
            }
            _ => {}
        }
    }
    Ok(new)
}

pub fn new_count(conn: &Connection) -> Result<i64, String> {
    conn.query_row("SELECT COUNT(*) FROM ext_fab_folder_file WHERE status = 'new'", [], |r| r.get(0)).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub id: i64,
    pub folder: String,
    pub name: String,
    pub path: String,
    pub size: i64,
    pub modified: i64,
    pub status: String,
    pub note: String,
    pub sheet: bool,
}

fn is_sheet(path: &str) -> bool {
    let lower = path.to_lowercase();
    [".xlsx", ".xls", ".csv"].iter().any(|ext| lower.ends_with(ext))
}

pub fn files(conn: &Connection, show_all: bool) -> Result<Vec<File>, String> {
    let filter = if show_all { "" } else { "WHERE f.status = 'new'" };
    let mut statement = conn
        .prepare(&format!(
            "SELECT f.id, c.label, f.path, f.size, f.modified, f.status, f.note FROM ext_fab_folder_file f JOIN ext_fab_connection c ON c.id = f.connection_id {filter} ORDER BY f.modified DESC LIMIT 300"
        ))
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |r| {
            let path: String = r.get(2)?;
            Ok(File {
                id: r.get(0)?,
                folder: r.get(1)?,
                name: Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                sheet: is_sheet(&path),
                path,
                size: r.get(3)?,
                modified: r.get(4)?,
                status: r.get(5)?,
                note: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// Reads a listed file, only if it is still inside its watched folder.
fn read_listed(conn: &Connection, id: i64) -> Result<(String, Vec<u8>), String> {
    let (path, root): (String, String) = conn
        .query_row("SELECT f.path, c.settings FROM ext_fab_folder_file f JOIN ext_fab_connection c ON c.id = f.connection_id WHERE f.id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or("That file is not in the list.")?;
    let settings: crate::connect::Settings = serde_json::from_str(&root).unwrap_or_default();
    let root = std::fs::canonicalize(settings.path.trim()).map_err(|_| "The watched folder is not there.".to_owned())?;
    let file = std::fs::canonicalize(&path).map_err(|_| "The file is not there any more.".to_owned())?;
    if !file.starts_with(&root) {
        return Err("That file is outside the watched folder.".to_owned());
    }
    let size = std::fs::metadata(&file).map_err(|e| e.to_string())?.len();
    if size > MAX_IMPORT_BYTES {
        return Err("That file is over 30 MB.".to_owned());
    }
    Ok((path, std::fs::read(&file).map_err(|e| e.to_string())?))
}

fn mark(conn: &Connection, id: i64, status: &str, note: &str) -> Result<(), String> {
    conn.execute("UPDATE ext_fab_folder_file SET status = ?2, note = ?3 WHERE id = ?1", params![id, status, note]).map_err(|e| e.to_string())?;
    Ok(())
}

/// Imports a listed spreadsheet as what she picks. Returns what was read.
pub fn import(conn: &Connection, id: i64, kind: &str, who: &str, now: i64) -> Result<String, String> {
    let (path, bytes) = read_listed(conn, id)?;
    if !is_sheet(&path) {
        return Err("Only a spreadsheet (xlsx, xls or csv) imports here. Use the Import page for PDFs and photos.".to_owned());
    }
    let text = match kind {
        "vendors" => format!("{} vendors", crate::vendors::import(conn, &bytes, now)?),
        "ups" => format!("{} UPS tracking numbers", crate::shipping::import(conn, &bytes, who, now)?),
        "tracker" => format!("{} jobs", crate::tracker::import(conn, &bytes, who, now)?),
        "purchase orders" => format!("{} past purchase orders", import_po_sheet(conn, &bytes, who, now)?),
        _ => return Err("Pick vendors, UPS invoice, job cost workbook or purchase orders.".to_owned()),
    };
    mark(conn, id, "imported", &format!("imported as {kind}: {text}"))?;
    Ok(text)
}

const PO_COLUMNS: &[&[&str]] = &[
    &["po number", "po #", "po no", "po", "purchase order", "purchase order number", "order number", "order #"],
    &["po date", "date", "order date", "date ordered"],
    &["vendor", "supplier", "vendor name", "supplier name", "decorator"],
    &["customer", "client", "customer name", "client name", "company", "ship to"],
    &["description", "item", "items", "product", "item description", "product description"],
    &["quantity", "qty", "units"],
    &["total", "amount", "po total", "cost", "total cost", "net"],
    &["status", "po status"],
    &["in hands", "in hands date", "in-hands", "due date", "ship date", "needed by"],
];

/// Her past purchase orders from her PO sheet. A re-import replaces the rows with the same PO
/// number, so the sheet can be imported again after she adds to it.
pub fn import_po_sheet(conn: &Connection, bytes: &[u8], who: &str, now: i64) -> Result<usize, String> {
    let table = crate::sheet::read(bytes)?;
    let (at, cols) = crate::sheet::header(&table, PO_COLUMNS, 2).ok_or("No PO number or vendor column found. Download the PO sheet as Excel (File, Download, Microsoft Excel) and import that.")?;
    if cols[0].is_none() && cols[2].is_none() {
        return Err("The sheet needs a PO number or a vendor column.".to_owned());
    }
    let cell = |row: &Vec<String>, i: usize| cols[i].and_then(|c| row.get(c)).cloned().unwrap_or_default();
    let mut count = 0;
    for row in table.iter().skip(at + 1) {
        let (number, vendor) = (cell(row, 0), cell(row, 2));
        if number.is_empty() && vendor.is_empty() {
            continue;
        }
        if row.iter().any(|cell| looks_like_card(cell)) {
            return Err("A row looks like it holds a card number. Card numbers are never kept here. Remove it from the sheet and import again.".to_owned());
        }
        if !number.is_empty() {
            conn.execute("DELETE FROM ext_fab_po_history WHERE po_number = ?1", params![number]).map_err(|e| e.to_string())?;
        }
        conn.execute(
            "INSERT INTO ext_fab_po_history (po_number, po_date, vendor, customer, description, quantity, amount_cents, status, in_hands, imported_by, imported_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![number, cell(row, 1), vendor, cell(row, 3), cell(row, 4), cell(row, 5), crate::sheet::cents(&cell(row, 6)).unwrap_or(0), cell(row, 7), cell(row, 8), who, now],
        )
        .map_err(|e| e.to_string())?;
        count += 1;
    }
    Ok(count)
}

/// A run of 13 to 19 digits, as a card number is written. Kept out of every import.
pub fn looks_like_card(text: &str) -> bool {
    let (mut digits, mut gap) = (0, false);
    for c in text.chars().chain(std::iter::once('.')) {
        if c.is_ascii_digit() {
            digits += 1;
            gap = false;
        } else if (c == ' ' || c == '-') && digits > 0 && !gap {
            gap = true;
        } else {
            if (13..=19).contains(&digits) {
                return true;
            }
            digits = 0;
            gap = false;
        }
    }
    false
}

pub fn po_history(conn: &Connection, search: &str) -> Result<Vec<Value>, String> {
    let like = format!("%{}%", search.trim());
    let mut statement = conn
        .prepare("SELECT po_number, po_date, vendor, customer, description, quantity, amount_cents, status, in_hands FROM ext_fab_po_history WHERE po_number LIKE ?1 OR vendor LIKE ?1 OR customer LIKE ?1 OR description LIKE ?1 ORDER BY po_date DESC, id DESC LIMIT 500")
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![like], |r| {
            Ok(json!({ "number": r.get::<_, String>(0)?, "date": r.get::<_, String>(1)?, "vendor": r.get::<_, String>(2)?, "customer": r.get::<_, String>(3)?, "description": r.get::<_, String>(4)?, "quantity": r.get::<_, String>(5)?, "amount": dollars(r.get(6)?), "status": r.get::<_, String>(7)?, "inHands": r.get::<_, String>(8)? }))
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn run_files(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let all: bool = opt(input, "all")?;
    Ok(json!({ "files": files(ctx.conn, all)?, "importAs": IMPORT_AS }))
}

pub fn run_file_import(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let kind: String = arg(input, "as")?;
    let text = import(ctx.conn, id, &kind, &crate::connect::who(ctx), ctx.now)?;
    ctx.audit("ext.connect.file_import", &format!("file:{id}"), &text)?;
    let mut out = run_files(ctx, input)?;
    out["imported"] = json!(text);
    Ok(out)
}

pub fn run_file_skip(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    mark(ctx.conn, id, "skipped", "skipped")?;
    run_files(ctx, input)
}

/// Past POs on the Purchase orders page.
pub fn run_po_history(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let search: String = opt(input, "search")?;
    Ok(json!({ "history": po_history(ctx.conn, &search)? }))
}

pub fn run_po_import(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let bytes: Vec<u8> = arg(input, "bytes")?;
    let count = import_po_sheet(ctx.conn, &bytes, &crate::connect::who(ctx), ctx.now)?;
    ctx.audit("ext.orders.po_history_import", "ext_fab_po_history", &format!("{count} purchase orders"))?;
    let mut out = run_po_history(ctx, &json!({}))?;
    out["imported"] = json!(count);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::test_db;

    #[test]
    fn new_and_changed_files_are_listed_and_a_sheet_imports_in_place() {
        let conn = test_db();
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("POs")).unwrap();
        std::fs::write(dir.path().join("POs/past.csv"), "PO #,Date,Vendor,Client,Item,Qty,Total,Status\nSYN-101,2026-11-02,SYNTHETIC Mills,SYNTHETIC Tap,Tees,48,\"$612.00\",Received\n,,,,,,,\n").unwrap();
        std::fs::write(dir.path().join("logo.png"), [1, 2, 3]).unwrap();
        std::fs::write(dir.path().join("~$lock.xlsx"), [0]).unwrap();
        std::fs::write(dir.path().join("desktop.ini"), [0]).unwrap();
        let settings = crate::connect::Settings { path: dir.path().to_string_lossy().into_owned(), purpose: "Price sheets".to_owned(), ..Default::default() };
        let id = crate::connect::save(&conn, None, "folder", "FAB Drive", &settings, "o", 1).unwrap();
        let c = crate::connect::get(&conn, id).unwrap();
        assert_eq!(scan(&conn, &c, 2).unwrap(), 2);
        assert_eq!(scan(&conn, &c, 3).unwrap(), 0, "nothing new the second time");
        let list = files(&conn, false).unwrap();
        let sheet = list.iter().find(|f| f.name == "past.csv").unwrap();
        let picture = list.iter().find(|f| f.name == "logo.png").unwrap();
        assert!(sheet.sheet && !picture.sheet);
        assert!(import(&conn, picture.id, "vendors", "o", 4).unwrap_err().contains("Import page"));
        assert_eq!(import(&conn, sheet.id, "purchase orders", "o", 4).unwrap(), "1 past purchase orders");
        let history = po_history(&conn, "mills").unwrap();
        assert_eq!((history[0]["number"].as_str(), history[0]["amount"].as_f64()), (Some("SYN-101"), Some(612.0)));
        assert_eq!(new_count(&conn).unwrap(), 1);
        std::fs::write(dir.path().join("POs/past.csv"), "PO #,Vendor,Total\nSYN-101,SYNTHETIC Mills,700\n").unwrap();
        assert_eq!(scan(&conn, &c, 5).unwrap(), 1, "a changed file is new again");
        assert_eq!(import(&conn, sheet.id, "purchase orders", "o", 6).unwrap(), "1 past purchase orders");
        assert_eq!(po_history(&conn, "").unwrap()[0]["amount"].as_f64(), Some(700.0), "the same PO number is replaced");
    }

    #[test]
    fn a_file_outside_the_folder_is_never_read() {
        let conn = test_db();
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.csv"), "a,b\n").unwrap();
        let settings = crate::connect::Settings { path: dir.path().to_string_lossy().into_owned(), ..Default::default() };
        let id = crate::connect::save(&conn, None, "folder", "Drive", &settings, "o", 1).unwrap();
        conn.execute("INSERT INTO ext_fab_folder_file (connection_id, path, size, modified, seen_at) VALUES (?1, ?2, 1, 1, 1)", params![id, outside.path().join("secret.csv").to_string_lossy()]).unwrap();
        let file_id = conn.last_insert_rowid();
        assert!(import(&conn, file_id, "vendors", "o", 2).unwrap_err().contains("outside the watched folder"));
    }

    #[test]
    fn a_card_number_in_a_po_sheet_stops_the_import() {
        let conn = test_db();
        let sheet = b"PO #,Vendor,Notes,Total\nSYN-1,SYNTHETIC Mills,paid with 4111 1111 1111 1111,10\n";
        assert!(import_po_sheet(&conn, sheet, "o", 1).unwrap_err().contains("card number"));
        assert!(!looks_like_card("PO 2026-11-02 qty 48 $612.00"));
    }
}
