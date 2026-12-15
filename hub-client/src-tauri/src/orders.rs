//! Purchase orders. The Hub makes the invoice; FAB sends the work to vendors. One purchase order
//! per vendor, numbered after the invoice, at cost. A vendor never sees the customer's price.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::hub::HubReads;
use crate::money::{cents, dollars};

pub const PART: &str = "ext.orders";
pub const PAGE: &str = "ext.orders.board";
pub const MIGRATION: &str = include_str!("../migrations/005_purchase_orders.sql");
pub const PO_STATUSES: &[&str] = &["draft", "sent", "confirmed", "received"];

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoRow {
    pub id: i64,
    pub number: String,
    pub invoice_id: i64,
    pub invoice_number: String,
    pub vendor: String,
    pub status: String,
    pub cost: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoLine {
    pub label: String,
    pub qty: f64,
    pub unit_cost: f64,
    pub invoice_line: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrder {
    pub id: i64,
    pub number: String,
    pub invoice_id: i64,
    pub invoice_number: String,
    pub vendor: String,
    pub status: String,
    pub ship_to: String,
    pub notes: String,
    pub lines: Vec<PoLine>,
    pub cost: f64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Assignment {
    /// The invoice line, counted from 0.
    pub line: usize,
    pub vendor: String,
}

/// Purchase orders, for one invoice or all of them.
pub fn rows(conn: &Connection, invoice_id: Option<i64>) -> Result<Vec<PoRow>, String> {
    let mut statement = conn
        .prepare(
            "SELECT p.id, p.number, p.invoice_id, p.invoice_number, p.vendor, p.status, \
             COALESCE((SELECT SUM(ROUND(l.qty * l.unit_cost_cents)) FROM ext_fab_po_line l WHERE l.po_id = p.id), 0) \
             FROM ext_fab_purchase_order p WHERE ?1 IS NULL OR p.invoice_id = ?1 ORDER BY p.id DESC",
        )
        .map_err(err)?;
    let rows = statement
        .query_map(params![invoice_id], |row| {
            Ok(PoRow {
                id: row.get(0)?,
                number: row.get(1)?,
                invoice_id: row.get(2)?,
                invoice_number: row.get(3)?,
                vendor: row.get(4)?,
                status: row.get(5)?,
                cost: dollars(row.get::<_, f64>(6)? as i64),
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// One purchase order per vendor from the lines the person assigned.
pub fn make(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, assignments: &[Assignment], ship_to: &str, who: &str, now: i64) -> Result<Vec<PoRow>, String> {
    let invoice = hub.invoice(invoice_id)?;
    if assignments.is_empty() {
        return Err("Assign at least one line to a vendor.".to_owned());
    }
    let mut vendors: Vec<String> = Vec::new();
    for assignment in assignments {
        if assignment.line >= invoice.lines.len() {
            return Err("That line is not on the invoice.".to_owned());
        }
        let vendor = assignment.vendor.trim();
        if vendor.is_empty() {
            return Err("Each assigned line needs a vendor.".to_owned());
        }
        if !vendors.iter().any(|known| known == vendor) {
            vendors.push(vendor.to_owned());
        }
    }
    let mut count: i64 = conn.query_row("SELECT COUNT(*) FROM ext_fab_purchase_order WHERE invoice_id = ?1", params![invoice_id], |row| row.get(0)).map_err(err)?;
    for vendor in vendors {
        count += 1;
        conn.execute(
            "INSERT INTO ext_fab_purchase_order (number, invoice_id, invoice_number, vendor, ship_to, created_by, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![format!("{}-PO{count}", invoice.number), invoice_id, invoice.number, vendor, ship_to.trim(), who, now],
        )
        .map_err(err)?;
        let po_id = conn.last_insert_rowid();
        for (position, assignment) in assignments.iter().filter(|item| item.vendor.trim() == vendor).enumerate() {
            let line = &invoice.lines[assignment.line];
            conn.execute(
                "INSERT INTO ext_fab_po_line (po_id, position, label, qty, unit_cost_cents, invoice_line) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![po_id, position as i64, line.label, line.qty, cents(line.unit_cost), assignment.line as i64],
            )
            .map_err(err)?;
        }
    }
    rows(conn, Some(invoice_id))
}

pub fn get(conn: &Connection, id: i64) -> Result<PurchaseOrder, String> {
    let (number, invoice_id, invoice_number, vendor, status, ship_to, notes, created_at): (String, i64, String, String, String, String, String, i64) = conn
        .query_row(
            "SELECT number, invoice_id, invoice_number, vendor, status, ship_to, notes, created_at FROM ext_fab_purchase_order WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?)),
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That purchase order is not in the list.".to_owned())?;
    let mut statement = conn.prepare("SELECT label, qty, unit_cost_cents, invoice_line FROM ext_fab_po_line WHERE po_id = ?1 ORDER BY position").map_err(err)?;
    let lines = statement
        .query_map(params![id], |row| Ok(PoLine { label: row.get(0)?, qty: row.get(1)?, unit_cost: dollars(row.get(2)?), invoice_line: row.get(3)? }))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let cost = dollars(lines.iter().map(|line| (cents(line.unit_cost) as f64 * line.qty).round() as i64).sum());
    Ok(PurchaseOrder { id, number, invoice_id, invoice_number, vendor, status, ship_to, notes, lines, cost, created_at })
}

pub fn mark(conn: &Connection, id: i64, status: &str, now: i64) -> Result<(), String> {
    if !PO_STATUSES.contains(&status) {
        return Err(format!("A purchase order is {}.", PO_STATUSES.join(", ")));
    }
    let changed = conn.execute("UPDATE ext_fab_purchase_order SET status = ?2, updated_at = ?3 WHERE id = ?1", params![id, status, now]).map_err(err)?;
    if changed == 0 {
        return Err("That purchase order is not in the list.".to_owned());
    }
    Ok(())
}

/// Supplier and decorator names already in FAB, offered when assigning lines.
pub fn vendors(conn: &Connection) -> Result<Vec<String>, String> {
    let mut statement = conn
        .prepare("SELECT supplier FROM ext_fab_product WHERE supplier <> '' UNION SELECT name FROM ext_fab_decorator ORDER BY 1 COLLATE NOCASE")
        .map_err(err)?;
    let names = statement.query_map([], |row| row.get(0)).map_err(err)?.collect::<Result<Vec<String>, _>>().map_err(err)?;
    Ok(names)
}

// Client commands (extension contract section 4).
use crate::cmd::{arg, opt, out, Ctx};
use serde_json::{json, Value};

fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.id.clone()).unwrap_or_else(|| "owner".to_owned())
}

/// Open invoices to choose from, the vendors already known, and every purchase order.
pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    let mut invoices = Vec::new();
    for id in ctx.invoice_ids()? {
        let invoice = ctx.invoice(id)?;
        if invoice.parent_number.is_none() {
            invoices.push(json!({ "id": invoice.id, "number": invoice.number, "title": invoice.title, "status": invoice.status }));
        }
    }
    Ok(json!({ "invoices": invoices, "vendors": vendors(ctx.conn)?, "statuses": PO_STATUSES, "purchaseOrders": rows(ctx.conn, None)? }))
}

/// The invoice's lines at cost, for assigning to vendors, and its purchase orders.
pub fn run_invoice(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "invoiceId")?;
    let invoice = ctx.invoice(id)?;
    let lines: Vec<Value> = invoice.lines.iter().map(|line| json!({ "label": line.label, "qty": line.qty, "unitCost": line.unit_cost })).collect();
    Ok(json!({ "id": invoice.id, "number": invoice.number, "title": invoice.title, "lines": lines, "purchaseOrders": rows(ctx.conn, Some(id))? }))
}

pub fn run_make(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let invoice_id: i64 = arg(input, "invoiceId")?;
    let assignments: Vec<Assignment> = arg(input, "assignments")?;
    let ship_to: String = opt(input, "shipTo")?;
    let made = make(ctx.conn, ctx, invoice_id, &assignments, &ship_to, &who(ctx), ctx.now)?;
    ctx.audit("ext.orders.make", &format!("invoice:{invoice_id}"), &format!("{} purchase orders", made.len()))?;
    out(made)
}

pub fn run_get(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(get(ctx.conn, arg(input, "id")?)?)
}

pub fn run_mark(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let status: String = arg(input, "status")?;
    mark(ctx.conn, id, &status, ctx.now)?;
    ctx.audit("ext.orders.mark", &format!("po:{id}"), &status)?;
    out(get(ctx.conn, id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};

    fn hub() -> FakeHub {
        FakeHub { invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC polo", 48.0, 12.5, 18.0), line("Embroidery run", 48.0, 4.75, 7.0)])], ..FakeHub::default() }
    }

    #[test]
    fn one_purchase_order_per_vendor_at_cost_numbered_after_the_invoice() {
        let conn = crate::money::test_db();
        let hub = hub();
        assert!(make(&conn, &hub, 1, &[], "", "staff", 1).is_err());
        assert!(make(&conn, &hub, 1, &[Assignment { line: 5, vendor: "X".to_owned() }], "", "staff", 1).is_err());
        assert!(make(&conn, &hub, 1, &[Assignment { line: 0, vendor: " ".to_owned() }], "", "staff", 1).is_err());
        let made = make(
            &conn,
            &hub,
            1,
            &[Assignment { line: 0, vendor: "SYNTHETIC Supplier".to_owned() }, Assignment { line: 1, vendor: "SYNTHETIC Decorator".to_owned() }],
            "SYNTHETIC Tap",
            "staff",
            2,
        )
        .unwrap();
        assert_eq!(made.len(), 2);
        let first = get(&conn, made.iter().find(|po| po.vendor == "SYNTHETIC Supplier").unwrap().id).unwrap();
        assert_eq!(first.number, "INV-0001-PO1");
        assert_eq!(first.cost, 600.0);
        assert!(!serde_json::to_string(&first).unwrap().contains("18.0"), "no customer price");
        let again = make(&conn, &hub, 1, &[Assignment { line: 1, vendor: "SYNTHETIC Decorator".to_owned() }], "", "staff", 3).unwrap();
        assert!(again.iter().any(|po| po.number == "INV-0001-PO3"));
        assert!(mark(&conn, first.id, "lost", 4).is_err());
        mark(&conn, first.id, "sent", 4).unwrap();
        assert_eq!(get(&conn, first.id).unwrap().status, "sent");
    }
}
