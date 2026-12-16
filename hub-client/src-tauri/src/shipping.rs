//! Shipping charges from her UPS invoices (the Billing Center export, CSV or Excel). Rows are found
//! by column names and summed per tracking number, so the detailed export with one row per charge
//! and the summary export both work. A charge goes on the job whose delivery has that tracking
//! number, or on the job she picks, and counts as that job's Shipping Cost.

use std::collections::BTreeMap;

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};

use crate::cmd::{arg, opt, Ctx};
use crate::hub::HubReads;
use crate::money::dollars;

pub const PART: &str = crate::production::PART;
pub const PAGE: &str = "ext.production.shipping";
pub const MIGRATION: &str = include_str!("../migrations/012_ups_charges.sql");

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Charge {
    pub id: i64,
    pub tracking: String,
    pub invoice_no: String,
    pub invoice_date: String,
    pub ship_date: String,
    pub ship_from: String,
    pub ship_to: String,
    pub service: String,
    pub amount: f64,
    pub invoice_id: Option<i64>,
    pub job: String,
}

const COLUMNS: &[&[&str]] = &[
    &["tracking number", "package tracking number", "tracking #", "tracking", "lead shipment number"],
    &["invoice number", "invoice #", "invoice"],
    &["invoice date"],
    &["shipment date", "ship date", "pickup date", "transaction date"],
    &["sender name", "sender company name", "shipper name", "ship from", "sender"],
    &["receiver name", "receiver company name", "consignee name", "ship to", "recipient", "receiver"],
    &["service level", "service", "charge description"],
    &["net amount", "net charges", "billed charge", "billed charges", "total charges", "total charge", "amount", "charge"],
];

#[derive(Default)]
struct Row {
    invoice_no: String,
    invoice_date: String,
    ship_date: String,
    ship_from: String,
    ship_to: String,
    service: String,
    cents: i64,
}

fn date(text: &str) -> String {
    let text = text.trim();
    // MM/DD/YYYY as UPS prints it.
    let parts: Vec<&str> = text.split('/').collect();
    if parts.len() == 3 {
        if let (Ok(month), Ok(day), Ok(year)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>(), parts[2].parse::<u32>()) {
            let year = if year < 100 { 2000 + year } else { year };
            return format!("{year:04}-{month:02}-{day:02}");
        }
    }
    text.chars().take(10).collect()
}

/// Imports a UPS invoice export. Each tracking number's charges are summed and replace what an
/// earlier import kept for it; a job already matched stays matched. Returns tracking numbers read.
pub fn import(conn: &Connection, bytes: &[u8], who: &str, now: i64) -> Result<usize, String> {
    let table = crate::sheet::read(bytes)?;
    let (at, cols) = crate::sheet::header(&table, COLUMNS, 2).ok_or("No Tracking Number column found. Export the invoice from the UPS Billing Center as CSV or Excel.")?;
    if cols[0].is_none() || cols[7].is_none() {
        return Err("The file needs a Tracking Number column and a charge column such as Net Amount.".to_owned());
    }
    let mut by_tracking: BTreeMap<String, Row> = BTreeMap::new();
    for row in table.iter().skip(at + 1) {
        let get = |index: usize| cols[index].and_then(|col| row.get(col)).map(|cell| cell.trim().to_owned()).unwrap_or_default();
        let tracking = get(0).replace(' ', "").to_uppercase();
        if tracking.len() < 8 || tracking.starts_with("TOTAL") {
            continue;
        }
        let Some(cents) = crate::sheet::cents(&get(7)) else { continue };
        let entry = by_tracking.entry(tracking).or_default();
        entry.cents += cents;
        for (slot, value) in [(&mut entry.invoice_no, get(1)), (&mut entry.invoice_date, date(&get(2))), (&mut entry.ship_date, date(&get(3))), (&mut entry.ship_from, get(4)), (&mut entry.ship_to, get(5)), (&mut entry.service, get(6))] {
            if slot.is_empty() {
                *slot = value;
            }
        }
    }
    if by_tracking.is_empty() {
        return Err("No charges with a tracking number were found in that file.".to_owned());
    }
    for (tracking, row) in &by_tracking {
        conn.execute(
            "INSERT INTO ext_fab_ups_charge (tracking, invoice_no, invoice_date, ship_date, ship_from, ship_to, service, amount_cents, imported_by, imported_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
             ON CONFLICT(tracking) DO UPDATE SET invoice_no = excluded.invoice_no, invoice_date = excluded.invoice_date, ship_date = excluded.ship_date, \
             ship_from = excluded.ship_from, ship_to = excluded.ship_to, service = excluded.service, amount_cents = excluded.amount_cents, \
             imported_by = excluded.imported_by, imported_at = excluded.imported_at",
            params![tracking, row.invoice_no, row.invoice_date, row.ship_date, row.ship_from, row.ship_to, row.service, row.cents, who, now],
        )
        .map_err(|e| e.to_string())?;
    }
    match_deliveries(conn)?;
    Ok(by_tracking.len())
}

/// Charges with no job yet go on the job whose delivery has the same tracking number.
pub fn match_deliveries(conn: &Connection) -> Result<usize, String> {
    conn.execute(
        "UPDATE ext_fab_ups_charge SET invoice_id = (SELECT d.invoice_id FROM ext_fab_delivery d \
         WHERE upper(replace(d.tracking, ' ', '')) = ext_fab_ups_charge.tracking LIMIT 1) \
         WHERE invoice_id IS NULL AND EXISTS (SELECT 1 FROM ext_fab_delivery d WHERE upper(replace(d.tracking, ' ', '')) = ext_fab_ups_charge.tracking)",
        [],
    )
    .map_err(|e| e.to_string())
}

pub fn assign(conn: &Connection, id: i64, invoice_id: Option<i64>) -> Result<(), String> {
    let changed = conn.execute("UPDATE ext_fab_ups_charge SET invoice_id = ?2 WHERE id = ?1", params![id, invoice_id]).map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("That charge is not on file.".to_owned());
    }
    Ok(())
}

/// Shipping charges on one job, in cents, for the job cost tracker.
pub fn job_cents(conn: &Connection, invoice_id: i64) -> Result<i64, String> {
    conn.query_row("SELECT COALESCE(SUM(amount_cents), 0) FROM ext_fab_ups_charge WHERE invoice_id = ?1", params![invoice_id], |row| row.get(0)).map_err(|e| e.to_string())
}

pub fn charges(conn: &Connection, hub: &dyn HubReads) -> Result<Vec<Charge>, String> {
    let mut statement = conn
        .prepare("SELECT id, tracking, invoice_no, invoice_date, ship_date, ship_from, ship_to, service, amount_cents, invoice_id FROM ext_fab_ups_charge ORDER BY ship_date DESC, id DESC")
        .map_err(|e| e.to_string())?;
    let rows: Vec<Charge> = statement
        .query_map([], |row| {
            Ok(Charge {
                id: row.get(0)?,
                tracking: row.get(1)?,
                invoice_no: row.get(2)?,
                invoice_date: row.get(3)?,
                ship_date: row.get(4)?,
                ship_from: row.get(5)?,
                ship_to: row.get(6)?,
                service: row.get(7)?,
                amount: dollars(row.get(8)?),
                invoice_id: row.get(9)?,
                job: String::new(),
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|mut charge| {
            charge.job = charge.invoice_id.and_then(|id| hub.invoice(id).ok()).map(|invoice| invoice.number).unwrap_or_default();
            charge
        })
        .collect())
}

fn board(ctx: &Ctx) -> Result<Value, String> {
    let list = charges(ctx.conn, ctx)?;
    let jobs: Vec<Value> = ctx
        .invoice_ids()?
        .into_iter()
        .filter_map(|id| ctx.invoice(id).ok())
        .filter(|invoice| invoice.parent_number.is_none())
        .map(|invoice| json!({ "id": invoice.id, "number": invoice.number, "title": invoice.title }))
        .collect();
    let unmatched = list.iter().filter(|charge| charge.invoice_id.is_none()).count();
    let total: f64 = list.iter().map(|charge| charge.amount).sum();
    Ok(json!({ "charges": list, "jobs": jobs, "unmatched": unmatched, "total": (total * 100.0).round() / 100.0 }))
}

pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    board(ctx)
}

pub fn run_import(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let bytes: Vec<u8> = arg(input, "bytes")?;
    let who = ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned());
    let count = import(ctx.conn, &bytes, &who, ctx.now)?;
    ctx.audit("ext.production.shipping_import", "ext_fab_ups_charge", &format!("{count} tracking numbers"))?;
    let mut out = board(ctx)?;
    out["imported"] = json!(count);
    Ok(out)
}

pub fn run_assign(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let job: Option<i64> = opt(input, "job")?;
    assign(ctx.conn, id, job)?;
    ctx.audit("ext.production.shipping_assign", &format!("ups:{id}"), &job.map(|job| format!("invoice:{job}")).unwrap_or_else(|| "none".to_owned()))?;
    board(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};

    #[test]
    fn ups_charges_sum_per_tracking_number_and_land_on_the_job() {
        let conn = crate::money::test_db();
        let hub = FakeHub { invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC tee", 1.0, 5.0, 10.0)])], ..FakeHub::default() };
        let delivery = crate::production::Delivery {
            id: 0,
            number: String::new(),
            delivered_on: "2026-12-15".into(),
            how: "shipped".into(),
            tracking: "1z 999 aa1 0123 4567 84".into(),
            received_by: String::new(),
            note: String::new(),
        };
        crate::production::deliver(&conn, &hub, 1, &delivery, "staff", 1).unwrap();
        let csv = b"Invoice Number,Invoice Date,Tracking Number,Shipment Date,Sender Name,Receiver Name,Charge Description,Net Amount\n\
SYN0001,12/16/2026,1Z999AA10123456784,12/15/2026,SYNTHETIC Merch,SYNTHETIC Tap,Ground,12.40\n\
SYN0001,12/16/2026,1Z999AA10123456784,12/15/2026,SYNTHETIC Merch,SYNTHETIC Tap,Fuel Surcharge,1.85\n\
SYN0001,12/16/2026,1Z999AA10999999999,12/14/2026,SYNTHETIC Merch,SYNTHETIC Club,Ground,\"$1,000.00\"\n\
,,TOTAL,,,,,1014.25\n";
        assert_eq!(import(&conn, csv, "owner", 2).unwrap(), 2);
        assert_eq!(import(&conn, csv, "owner", 3).unwrap(), 2, "a second import replaces, it does not add");
        assert_eq!(job_cents(&conn, 1).unwrap(), 1_425, "matched by the delivery's tracking number");
        let list = charges(&conn, &hub).unwrap();
        let other = list.iter().find(|charge| charge.invoice_id.is_none()).unwrap();
        assert_eq!((other.amount, other.ship_date.as_str()), (1000.0, "2026-12-14"));
        assign(&conn, other.id, Some(1)).unwrap();
        assert_eq!(job_cents(&conn, 1).unwrap(), 101_425);
        assert!(import(&conn, b"Item,Qty\nPen,5\n", "owner", 4).is_err());
    }
}
