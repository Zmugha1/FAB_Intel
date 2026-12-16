//! Purchase orders. The Hub makes the invoice; FAB sends the work to vendors. One purchase order
//! per vendor, numbered after the invoice, at cost. A vendor never sees the customer's price.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::hub::HubReads;
use crate::money::{cents, dollars};

pub const PART: &str = "ext.orders";
pub const PAGE: &str = "ext.orders.board";
pub const MIGRATION: &str = include_str!("../migrations/005_purchase_orders.sql");
pub const DETAIL_MIGRATION: &str = include_str!("../migrations/007_po_detail.sql");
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
    /// Who approved it to go to the vendor. Empty while it waits for the owner.
    pub approved_by: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoLine {
    pub label: String,
    pub qty: f64,
    pub unit_cost: f64,
    pub invoice_line: i64,
    pub item_no: String,
    /// Printed under the item: size, backing, colors, production time.
    pub description: String,
}

/// A vendor's own lines for the top of a purchase order, and the terms she uses with them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Vendor {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub phone2: String,
    pub email: String,
    /// Her customer number with this vendor.
    pub customer_no: String,
    pub ship_via: String,
    pub fob: String,
    pub shipping_terms: String,
    pub payment: String,
    pub notes: String,
    /// Her Preferred Vendors columns (migration 010).
    pub website: String,
    pub contact: String,
    pub products: String,
    pub us_warehouse: String,
    pub decoration_type: String,
    pub asi_number: String,
}

/// The Bill To and Ship To block: her business, with the person to address.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Party {
    pub attn: String,
    pub name: String,
    pub address: String,
    pub phone: String,
    pub email: String,
}

/// What a person sets on an order before it goes out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PoHeader {
    pub ship_to: String,
    pub ship_via: String,
    pub fob: String,
    pub shipping_terms: String,
    pub payment: String,
    pub delivery_date: String,
    pub remarks: String,
    pub notes: String,
    pub tax: f64,
    pub shipping: f64,
    pub other: f64,
    pub authorized_by: String,
    /// Item numbers and descriptions by line, in order. Missing lines keep theirs.
    pub lines: Vec<PoLineEdit>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PoLineEdit {
    pub item_no: String,
    pub description: String,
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
    pub business_id: Option<i64>,
    pub ship_via: String,
    pub fob: String,
    pub shipping_terms: String,
    pub payment: String,
    pub delivery_date: String,
    pub remarks: String,
    pub tax: f64,
    pub shipping: f64,
    pub other: f64,
    pub total: f64,
    pub authorized_by: String,
    /// The vendor's directory entry, or an empty one with only the name.
    pub vendor_detail: Vendor,
    /// Who approved it to go to the vendor. Empty while it waits for the owner.
    pub approved_by: String,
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
             COALESCE((SELECT SUM(ROUND(l.qty * l.unit_cost_cents)) FROM ext_fab_po_line l WHERE l.po_id = p.id), 0), p.approved_by \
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
                approved_by: row.get(7)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// One purchase order per vendor from the lines the person assigned.
pub fn make(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, assignments: &[Assignment], ship_to: &str, who: &str, now: i64) -> Result<Vec<PoRow>, String> {
    make_as(conn, hub, invoice_id, assignments, ship_to, who, "", now)
}

#[allow(clippy::too_many_arguments)]
pub fn make_as(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, assignments: &[Assignment], ship_to: &str, who: &str, authorized_by: &str, now: i64) -> Result<Vec<PoRow>, String> {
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
        let terms = vendor_get(conn, &vendor)?;
        conn.execute(
            "INSERT INTO ext_fab_purchase_order (number, invoice_id, invoice_number, vendor, ship_to, created_by, created_at, updated_at, business_id, ship_via, fob, shipping_terms, payment, authorized_by) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                format!("{}-PO{count}", invoice.number),
                invoice_id,
                invoice.number,
                vendor,
                ship_to.trim(),
                who,
                now,
                invoice.business_id,
                terms.ship_via,
                terms.fob,
                terms.shipping_terms,
                terms.payment,
                authorized_by.trim()
            ],
        )
        .map_err(err)?;
        let po_id = conn.last_insert_rowid();
        for (position, assignment) in assignments.iter().filter(|item| item.vendor.trim() == vendor).enumerate() {
            let line = &invoice.lines[assignment.line];
            conn.execute(
                "INSERT INTO ext_fab_po_line (po_id, position, label, qty, unit_cost_cents, invoice_line, description) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![po_id, position as i64, line.label, line.qty, cents(line.unit_cost), assignment.line as i64, line.description],
            )
            .map_err(err)?;
        }
    }
    rows(conn, Some(invoice_id))
}

pub fn get(conn: &Connection, id: i64) -> Result<PurchaseOrder, String> {
    type Head = (String, i64, String, String, String, String, String, i64, Option<i64>, String, String, String, String, String, String, i64, i64, i64, String);
    let head: Head = conn
        .query_row(
            "SELECT number, invoice_id, invoice_number, vendor, status, ship_to, notes, created_at, business_id, ship_via, fob, shipping_terms, payment, \
             delivery_date, remarks, tax_cents, shipping_cents, other_cents, authorized_by FROM ext_fab_purchase_order WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?,
                    row.get(10)?, row.get(11)?, row.get(12)?, row.get(13)?, row.get(14)?, row.get(15)?, row.get(16)?, row.get(17)?, row.get(18)?,
                ))
            },
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That purchase order is not in the list.".to_owned())?;
    let (number, invoice_id, invoice_number, vendor, status, ship_to, notes, created_at, business_id, ship_via, fob, shipping_terms, payment, delivery_date, remarks, tax, shipping, other, authorized_by) = head;
    let mut statement = conn
        .prepare("SELECT label, qty, unit_cost_cents, invoice_line, item_no, description FROM ext_fab_po_line WHERE po_id = ?1 ORDER BY position")
        .map_err(err)?;
    let lines = statement
        .query_map(params![id], |row| {
            Ok(PoLine { label: row.get(0)?, qty: row.get(1)?, unit_cost: dollars(row.get(2)?), invoice_line: row.get(3)?, item_no: row.get(4)?, description: row.get(5)? })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let cost_cents: i64 = lines.iter().map(|line| (cents(line.unit_cost) as f64 * line.qty).round() as i64).sum();
    let vendor_detail = vendor_get(conn, &vendor)?;
    Ok(PurchaseOrder {
        id,
        number,
        invoice_id,
        invoice_number,
        vendor,
        status,
        ship_to,
        notes,
        lines,
        cost: dollars(cost_cents),
        created_at,
        business_id,
        ship_via,
        fob,
        shipping_terms,
        payment,
        delivery_date,
        remarks,
        tax: dollars(tax),
        shipping: dollars(shipping),
        other: dollars(other),
        total: dollars(cost_cents + tax + shipping + other),
        authorized_by,
        vendor_detail,
        approved_by: conn.query_row("SELECT approved_by FROM ext_fab_purchase_order WHERE id = ?1", params![id], |row| row.get(0)).map_err(err)?,
    })
}

/// Saves what a person sets on an order. A sent or later order keeps its amounts.
pub fn save(conn: &Connection, id: i64, header: &PoHeader, now: i64) -> Result<(), String> {
    for (label, value) in [("Tax", header.tax), ("Shipping", header.shipping), ("Other", header.other)] {
        if !value.is_finite() || value < 0.0 {
            return Err(format!("{label} is zero or more."));
        }
    }
    if !header.delivery_date.is_empty() && !crate::production::is_date(&header.delivery_date) && header.delivery_date.trim().to_uppercase() != "ASAP" {
        return Err("The delivery date is YYYY-MM-DD or ASAP.".to_owned());
    }
    let changed = conn
        .execute(
            "UPDATE ext_fab_purchase_order SET ship_to = ?2, ship_via = ?3, fob = ?4, shipping_terms = ?5, payment = ?6, delivery_date = ?7, remarks = ?8, \
             notes = ?9, tax_cents = ?10, shipping_cents = ?11, other_cents = ?12, authorized_by = ?13, updated_at = ?14 WHERE id = ?1",
            params![
                id,
                header.ship_to.trim(),
                header.ship_via.trim(),
                header.fob.trim(),
                header.shipping_terms.trim(),
                header.payment.trim(),
                header.delivery_date.trim(),
                header.remarks.trim(),
                header.notes.trim(),
                cents(header.tax),
                cents(header.shipping),
                cents(header.other),
                header.authorized_by.trim(),
                now
            ],
        )
        .map_err(err)?;
    if changed == 0 {
        return Err("That purchase order is not in the list.".to_owned());
    }
    for (position, line) in header.lines.iter().enumerate() {
        conn.execute(
            "UPDATE ext_fab_po_line SET item_no = ?3, description = ?4 WHERE po_id = ?1 AND position = ?2",
            params![id, position as i64, line.item_no.trim(), line.description.trim()],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// The vendor's directory entry, or an empty one with only the name.
pub fn vendor_get(conn: &Connection, name: &str) -> Result<Vendor, String> {
    let found = conn
        .query_row(
            "SELECT name, address, phone, phone2, email, customer_no, ship_via, fob, shipping_terms, payment, notes, website, contact, products, us_warehouse, decoration_type, asi_number FROM ext_fab_vendor WHERE name = ?1",
            params![name.trim()],
            |row| {
                Ok(Vendor {
                    name: row.get(0)?,
                    address: row.get(1)?,
                    phone: row.get(2)?,
                    phone2: row.get(3)?,
                    email: row.get(4)?,
                    customer_no: row.get(5)?,
                    ship_via: row.get(6)?,
                    fob: row.get(7)?,
                    shipping_terms: row.get(8)?,
                    payment: row.get(9)?,
                    website: row.get(11)?,
                    contact: row.get(12)?,
                    products: row.get(13)?,
                    us_warehouse: row.get(14)?,
                    decoration_type: row.get(15)?,
                    asi_number: row.get(16)?,
                    notes: row.get(10)?,
                })
            },
        )
        .optional()
        .map_err(err)?;
    Ok(found.unwrap_or_else(|| Vendor { name: name.trim().to_owned(), ..Vendor::default() }))
}

pub fn vendor_save(conn: &Connection, vendor: &Vendor, now: i64) -> Result<Vendor, String> {
    let name = vendor.name.trim();
    if name.is_empty() {
        return Err("A vendor needs a name.".to_owned());
    }
    conn.execute(
        "INSERT INTO ext_fab_vendor (name, address, phone, phone2, email, customer_no, ship_via, fob, shipping_terms, payment, notes, updated_at, \
         website, contact, products, us_warehouse, decoration_type, asi_number) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18) \
         ON CONFLICT(name) DO UPDATE SET address = excluded.address, phone = excluded.phone, phone2 = excluded.phone2, email = excluded.email, \
         customer_no = excluded.customer_no, ship_via = excluded.ship_via, fob = excluded.fob, shipping_terms = excluded.shipping_terms, \
         payment = excluded.payment, notes = excluded.notes, updated_at = excluded.updated_at, website = excluded.website, contact = excluded.contact, \
         products = excluded.products, us_warehouse = excluded.us_warehouse, decoration_type = excluded.decoration_type, asi_number = excluded.asi_number",
        params![
            name,
            vendor.address.trim(),
            vendor.phone.trim(),
            vendor.phone2.trim(),
            vendor.email.trim(),
            vendor.customer_no.trim(),
            vendor.ship_via.trim(),
            vendor.fob.trim(),
            vendor.shipping_terms.trim(),
            vendor.payment.trim(),
            vendor.notes.trim(),
            now,
            vendor.website.trim(),
            vendor.contact.trim(),
            vendor.products.trim(),
            vendor.us_warehouse.trim(),
            vendor.decoration_type.trim(),
            vendor.asi_number.trim()
        ],
    )
    .map_err(err)?;
    vendor_get(conn, name)
}

/// Bill To and Ship To for her business on this order.
pub fn bill_to(hub: &dyn HubReads, business_id: Option<i64>, attn: &str) -> Party {
    let business = business_id.and_then(|id| hub.business(Some(id)).ok().flatten());
    match business {
        Some(business) => Party { attn: attn.to_owned(), name: business.name, address: business.address, phone: business.phone, email: business.email },
        None => Party { attn: attn.to_owned(), ..Party::default() },
    }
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

/// Her rule, for now: every purchase order is approved by the owner before it goes to the vendor.
/// Staff may draft; only the owner moves a purchase order past draft until it is approved, and an
/// owner sending it approves it.
pub fn mark_as(conn: &Connection, id: i64, status: &str, owner: bool, who: &str, now: i64) -> Result<(), String> {
    let approved: String = conn.query_row("SELECT approved_by FROM ext_fab_purchase_order WHERE id = ?1", params![id], |row| row.get(0)).optional().map_err(err)?.ok_or("That purchase order is not in the list.")?;
    if status != "draft" && approved.is_empty() {
        if !owner {
            return Err("This purchase order waits for the owner's approval before it goes to the vendor.".to_owned());
        }
        approve(conn, id, who, now)?;
    }
    mark(conn, id, status, now)
}

pub fn approve(conn: &Connection, id: i64, who: &str, now: i64) -> Result<(), String> {
    let changed = conn.execute("UPDATE ext_fab_purchase_order SET approved_by = ?2, approved_at = ?3 WHERE id = ?1", params![id, who, now]).map_err(err)?;
    if changed == 0 {
        return Err("That purchase order is not in the list.".to_owned());
    }
    Ok(())
}

/// Supplier and decorator names already in FAB, offered when assigning lines.
pub fn vendors(conn: &Connection) -> Result<Vec<String>, String> {
    let mut statement = conn
        .prepare(
            "SELECT supplier FROM ext_fab_product WHERE supplier <> '' UNION SELECT name FROM ext_fab_decorator UNION SELECT name FROM ext_fab_vendor ORDER BY 1 COLLATE NOCASE",
        )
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
    let authorized = ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_default();
    let made = make_as(ctx.conn, ctx, invoice_id, &assignments, &ship_to, &who(ctx), &authorized, ctx.now)?;
    ctx.audit("ext.orders.make", &format!("invoice:{invoice_id}"), &format!("{} purchase orders", made.len()))?;
    out(made)
}

/// The order with Bill To filled from her business. Ship To is her business unless the order says
/// otherwise.
pub fn run_get(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let po = get(ctx.conn, arg(input, "id")?)?;
    let bill = bill_to(ctx, po.business_id, &po.authorized_by);
    let mut value = serde_json::to_value(&po).map_err(|e| e.to_string())?;
    value["billTo"] = serde_json::to_value(&bill).map_err(|e| e.to_string())?;
    // Her saved letterhead, when the business has one, prints at the top of the order.
    value["business"] = serde_json::to_value(ctx.business(po.business_id).ok().flatten()).map_err(|e| e.to_string())?;
    Ok(value)
}

pub fn run_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let header: PoHeader = arg(input, "header")?;
    save(ctx.conn, id, &header, ctx.now)?;
    ctx.audit("ext.orders.save", &format!("po:{id}"), "details saved")?;
    run_get(ctx, &json!({ "id": id }))
}

pub fn run_vendor(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let name: String = arg(input, "name")?;
    out(vendor_get(ctx.conn, &name)?)
}

pub fn run_vendor_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let vendor: Vendor = arg(input, "vendor")?;
    let saved = vendor_save(ctx.conn, &vendor, ctx.now)?;
    ctx.audit("ext.orders.vendor_save", &format!("vendor:{}", saved.name), "vendor details saved")?;
    out(saved)
}

fn is_owner(ctx: &Ctx) -> bool {
    let owner = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    ctx.user.as_ref().map_or(true, |user| user.role == owner)
}

fn person(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned())
}

pub fn run_approve(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    if !is_owner(ctx) {
        return Err("Only the owner approves a purchase order.".to_owned());
    }
    let id: i64 = arg(input, "id")?;
    approve(ctx.conn, id, &person(ctx), ctx.now)?;
    ctx.audit("ext.orders.approve", &format!("po:{id}"), "approved")?;
    out(get(ctx.conn, id)?)
}

pub fn run_mark(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let status: String = arg(input, "status")?;
    mark_as(ctx.conn, id, &status, is_owner(ctx), &person(ctx), ctx.now)?;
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

    #[test]
    fn an_order_carries_her_vendor_terms_header_and_totals_like_her_own() {
        let conn = crate::money::test_db();
        let mut hub = hub();
        hub.invoices[0].business_id = Some(1);
        hub.invoices[0].lines[0].description = "Size 12 x 5 in\nMerrow border".to_owned();
        vendor_save(
            &conn,
            &Vendor {
                name: "SYNTHETIC Emblem".to_owned(),
                address: "1 SYNTHETIC Cir\nSometown, IN 00000".to_owned(),
                phone: "(000) 000-0000".to_owned(),
                ship_via: "Ground".to_owned(),
                fob: "Sometown, IN".to_owned(),
                shipping_terms: "Our UPS account".to_owned(),
                payment: "CC".to_owned(),
                ..Vendor::default()
            },
            1,
        )
        .unwrap();
        assert!(vendor_save(&conn, &Vendor::default(), 1).is_err());
        let made = make_as(&conn, &hub, 1, &[Assignment { line: 0, vendor: "synthetic emblem".to_owned() }], "", "staff", "SYNTHETIC Owner", 2).unwrap();
        let po = get(&conn, made[0].id).unwrap();
        assert_eq!((po.ship_via.as_str(), po.payment.as_str(), po.authorized_by.as_str()), ("Ground", "CC", "SYNTHETIC Owner"), "her terms fill in");
        assert_eq!(po.lines[0].description, "Size 12 x 5 in\nMerrow border");
        assert_eq!(po.vendor_detail.phone, "(000) 000-0000");
        let header = PoHeader {
            ship_via: "Ground".to_owned(),
            delivery_date: "ASAP".to_owned(),
            remarks: "Please call with any questions.".to_owned(),
            tax: 0.0,
            shipping: 12.5,
            other: 0.0,
            authorized_by: "SYNTHETIC Owner".to_owned(),
            lines: vec![PoLineEdit { item_no: "Custom".to_owned(), description: "Size 12 x 5 in".to_owned() }],
            ..PoHeader::default()
        };
        save(&conn, po.id, &header, 3).unwrap();
        let po = get(&conn, po.id).unwrap();
        assert_eq!((po.cost, po.shipping, po.total), (600.0, 12.5, 612.5));
        assert_eq!(po.lines[0].item_no, "Custom");
        assert!(save(&conn, po.id, &PoHeader { shipping: -1.0, ..PoHeader::default() }, 4).is_err());
        assert!(save(&conn, po.id, &PoHeader { delivery_date: "soon".to_owned(), ..PoHeader::default() }, 4).is_err());
        let bill = bill_to(&hub, po.business_id, &po.authorized_by);
        assert_eq!((bill.name.as_str(), bill.attn.as_str()), ("SYNTHETIC Merch", "SYNTHETIC Owner"));
        assert!(bill.address.contains("SYNTHETIC St"));
    }
}
