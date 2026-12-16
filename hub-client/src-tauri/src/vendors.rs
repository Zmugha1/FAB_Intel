//! Vendor directory in the owner's own columns (her Preferred Vendors sheet): name, address,
//! phones, email, website, contact, products, US warehouse, decoration type, ASI number, and the
//! terms each purchase order starts from. Her sheet comes in by column names; an import or a read
//! document fills only what is given and never blanks out what she already entered.

use rusqlite::{params, Connection};
use serde_json::{json, Value};

use crate::cmd::{arg, Ctx};
use crate::orders::{vendor_get, vendor_save, Vendor};

pub const PART: &str = crate::orders::PART;
pub const PAGE: &str = "ext.orders.vendors";
pub const MIGRATION: &str = include_str!("../migrations/010_vendor_directory.sql");

fn keep(new: &str, old: &str) -> String {
    if new.trim().is_empty() { old.to_owned() } else { new.trim().to_owned() }
}

/// Saves a vendor, keeping any field the new one leaves empty.
pub fn save_merged(conn: &Connection, vendor: &Vendor, now: i64) -> Result<Vendor, String> {
    let old = vendor_get(conn, &vendor.name)?;
    let merged = Vendor {
        name: vendor.name.trim().to_owned(),
        address: keep(&vendor.address, &old.address),
        phone: keep(&vendor.phone, &old.phone),
        phone2: keep(&vendor.phone2, &old.phone2),
        email: keep(&vendor.email, &old.email),
        customer_no: keep(&vendor.customer_no, &old.customer_no),
        ship_via: keep(&vendor.ship_via, &old.ship_via),
        fob: keep(&vendor.fob, &old.fob),
        shipping_terms: keep(&vendor.shipping_terms, &old.shipping_terms),
        payment: keep(&vendor.payment, &old.payment),
        notes: keep(&vendor.notes, &old.notes),
        website: keep(&vendor.website, &old.website),
        contact: keep(&vendor.contact, &old.contact),
        products: keep(&vendor.products, &old.products),
        us_warehouse: keep(&vendor.us_warehouse, &old.us_warehouse),
        decoration_type: keep(&vendor.decoration_type, &old.decoration_type),
        asi_number: keep(&vendor.asi_number, &old.asi_number),
    };
    vendor_save(conn, &merged, now)
}

pub fn list(conn: &Connection) -> Result<Vec<Vendor>, String> {
    let mut statement = conn.prepare("SELECT name FROM ext_fab_vendor ORDER BY name COLLATE NOCASE").map_err(|e| e.to_string())?;
    let names: Vec<String> = statement.query_map([], |row| row.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    names.iter().map(|name| vendor_get(conn, name)).collect()
}

const COLUMNS: &[&[&str]] = &[
    &["vendor name", "vendor", "company name", "company", "supplier name", "supplier", "name"],
    &["address", "street address", "street"],
    &["city"],
    &["state"],
    &["zip", "zip code", "postal code"],
    &["phone", "main phone", "telephone", "phone number"],
    &["phone 2", "second phone", "alt phone", "toll free", "fax"],
    &["email", "e-mail", "contact email"],
    &["website", "web site", "web", "url", "site"],
    &["contact", "contact name", "rep", "sales rep", "account rep"],
    &["products", "product", "product line", "what they sell", "items"],
    &["us warehouse", "usa warehouse", "warehoused in usa", "warehouse", "us stock"],
    &["decoration type", "decoration", "decoration method", "decor"],
    &["asi number", "asi #", "asi"],
    &["customer number", "customer #", "account number", "account #"],
    &["notes", "note", "comments"],
];

/// Reads her vendor sheet (xlsx or CSV) and adds or fills each vendor by name. Returns how many.
pub fn import(conn: &Connection, bytes: &[u8], now: i64) -> Result<usize, String> {
    let table = crate::sheet::read(bytes)?;
    let (at, cols) = crate::sheet::header(&table, COLUMNS, 2).ok_or("No vendor column found. The first row of the sheet needs a column named Vendor (or Company) and one more such as Phone or Website.")?;
    if cols[0].is_none() {
        return Err("No column named Vendor or Company was found.".to_owned());
    }
    let mut count = 0;
    for row in table.iter().skip(at + 1) {
        let get = |index: usize| cols[index].and_then(|col| row.get(col)).map(|cell| cell.trim().to_owned()).unwrap_or_default();
        let name = get(0);
        if name.is_empty() {
            continue;
        }
        let place = [get(2), [get(3), get(4)].iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(" ")]
            .iter()
            .filter(|part| !part.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let address = [get(1), place].iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join("\n");
        let vendor = Vendor {
            name,
            address,
            phone: get(5),
            phone2: get(6),
            email: get(7),
            website: get(8),
            contact: get(9),
            products: get(10),
            us_warehouse: get(11),
            decoration_type: get(12),
            asi_number: get(13),
            customer_no: get(14),
            notes: get(15),
            ..Vendor::default()
        };
        save_merged(conn, &vendor, now)?;
        count += 1;
    }
    Ok(count)
}

pub fn remove(conn: &Connection, name: &str) -> Result<(), String> {
    let used: i64 = conn
        .query_row("SELECT COUNT(*) FROM ext_fab_purchase_order WHERE vendor = ?1 COLLATE NOCASE", params![name.trim()], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    if used > 0 {
        return Err("This vendor has purchase orders, so it stays in the directory.".to_owned());
    }
    conn.execute("DELETE FROM ext_fab_vendor WHERE name = ?1", params![name.trim()]).map_err(|e| e.to_string())?;
    Ok(())
}

fn board(ctx: &Ctx) -> Result<Value, String> {
    Ok(json!({ "vendors": list(ctx.conn)? }))
}

pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    board(ctx)
}

pub fn run_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let vendor: Vendor = arg(input, "vendor")?;
    // The page sends the whole record, so an emptied field is meant: save as given.
    vendor_save(ctx.conn, &vendor, ctx.now)?;
    ctx.audit("ext.orders.vendor_edit", "ext_fab_vendor", &vendor.name)?;
    board(ctx)
}

pub fn run_import(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let bytes: Vec<u8> = arg(input, "bytes")?;
    let count = import(ctx.conn, &bytes, ctx.now)?;
    ctx.audit("ext.orders.vendor_import", "ext_fab_vendor", &format!("{count} vendors"))?;
    let mut out = board(ctx)?;
    out["imported"] = json!(count);
    Ok(out)
}

pub fn run_remove(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let name: String = arg(input, "name")?;
    remove(ctx.conn, &name)?;
    ctx.audit("ext.orders.vendor_remove", "ext_fab_vendor", &name)?;
    board(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_vendor_sheet_comes_in_by_column_names_and_fills_without_blanking() {
        let conn = crate::money::test_db();
        vendor_save(&conn, &Vendor { name: "SYNTHETIC Wear".into(), ship_via: "Ground".into(), phone: "(000) 000-0001".into(), ..Vendor::default() }, 1).unwrap();
        let sheet = b"Preferred Vendors\n\nCompany,Address,City,State,Zip,Phone,Website,Contact,Products,US Warehouse,Decoration Type,ASI #\n\
SYNTHETIC Wear,1 SYNTHETIC Way,Sometown,WI,00000,,synthetic.example,SYNTHETIC Rep,Tees and fleece,Yes,Screen print,123456\n\
SYNTHETIC Caps,,,,,(000) 000-0002,,,Hats,No,Embroidery,\n,,,,,,,,,,,\n";
        assert_eq!(import(&conn, sheet, 2).unwrap(), 2);
        let wear = vendor_get(&conn, "synthetic wear").unwrap();
        assert_eq!(wear.address, "1 SYNTHETIC Way\nSometown, WI 00000");
        assert_eq!((wear.phone.as_str(), wear.ship_via.as_str()), ("(000) 000-0001", "Ground"), "an empty cell keeps what she had");
        assert_eq!((wear.us_warehouse.as_str(), wear.decoration_type.as_str(), wear.asi_number.as_str()), ("Yes", "Screen print", "123456"));
        assert_eq!(list(&conn).unwrap().len(), 2);
        assert!(import(&conn, b"Item,Qty\nPen,5\n", 3).is_err());
        remove(&conn, "SYNTHETIC Caps").unwrap();
        assert_eq!(list(&conn).unwrap().len(), 1);
    }
}
