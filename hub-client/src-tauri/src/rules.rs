//! The owner's own terms, with her values: the restocking fee once an order ships, decorated orders
//! that cannot be cancelled, payment in full before delivery, and the notice and fee on a monthly
//! service contract. Her terms print on every sales order. Service contracts say when each month
//! is due to bill and what ending one costs; her Morning Brief lists the ones to bill.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::cmd::{arg, opt, out, Ctx};
use crate::hub::{ExtBusiness, ExtContact, HubReads};
use crate::money::{cents, dollars};

pub const PART: &str = crate::spend::PART;
pub const PAGE: &str = "ext.spend.rules";
pub const MIGRATION: &str = include_str!("../migrations/013_owner_rules.sql");

/// Her terms, each with a starting wording. Values in braces come from the numbers below.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Terms {
    /// Percent of the order kept when a shipped order is cancelled. Empty until she sets it.
    pub restocking_pct: String,
    pub cancel_text: String,
    pub payment_text: String,
    /// Default notice, in days, to end a monthly service contract.
    pub notice_days: String,
    /// Default fee, as a percent of one month, to end a contract early. Empty for none.
    pub contract_fee_pct: String,
    pub contract_text: String,
}

impl Default for Terms {
    fn default() -> Self {
        Terms {
            restocking_pct: String::new(),
            cancel_text: "Orders can be cancelled until they ship. After an order ships, a restocking fee of {restocking} applies. Decorated orders cannot be cancelled or returned unless the mistake is ours.".to_owned(),
            payment_text: "Payment in full is due before delivery.".to_owned(),
            notice_days: "30".to_owned(),
            contract_fee_pct: String::new(),
            contract_text: "Monthly services continue until cancelled in writing with {notice} days' notice.".to_owned(),
        }
    }
}

const KEYS: &[&str] = &["restocking_pct", "cancel_text", "payment_text", "notice_days", "contract_fee_pct", "contract_text"];

fn setting(conn: &Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT value FROM ext_fab_setting WHERE key = ?1", params![format!("terms.{key}")], |row| row.get(0)).optional().map_err(|e| e.to_string())
}

pub fn terms(conn: &Connection) -> Result<Terms, String> {
    let mut out = Terms::default();
    for key in KEYS {
        if let Some(value) = setting(conn, key)? {
            match *key {
                "restocking_pct" => out.restocking_pct = value,
                "cancel_text" => out.cancel_text = value,
                "payment_text" => out.payment_text = value,
                "notice_days" => out.notice_days = value,
                "contract_fee_pct" => out.contract_fee_pct = value,
                _ => out.contract_text = value,
            }
        }
    }
    Ok(out)
}

fn percent(text: &str, what: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    match text.trim().trim_end_matches('%').parse::<f64>() {
        Ok(value) if (0.0..=100.0).contains(&value) => Ok(()),
        _ => Err(format!("Give the {what} as a percent from 0 to 100.")),
    }
}

pub fn save_terms(conn: &Connection, terms: &Terms, who: &str, now: i64) -> Result<(), String> {
    percent(&terms.restocking_pct, "restocking fee")?;
    percent(&terms.contract_fee_pct, "contract fee")?;
    if terms.notice_days.trim().parse::<u32>().is_err() {
        return Err("Give the notice as a number of days.".to_owned());
    }
    let values = [&terms.restocking_pct, &terms.cancel_text, &terms.payment_text, &terms.notice_days, &terms.contract_fee_pct, &terms.contract_text];
    for (key, value) in KEYS.iter().zip(values) {
        conn.execute(
            "INSERT INTO ext_fab_setting (key, value, updated_by, updated_at) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_by = excluded.updated_by, updated_at = excluded.updated_at",
            params![format!("terms.{key}"), value.trim().trim_end_matches('%'), who, now],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Her terms as they print: values filled in, or a plain note where she has not set one.
pub fn printed(terms: &Terms) -> Vec<String> {
    let restocking = if terms.restocking_pct.trim().is_empty() { "[restocking fee not set]".to_owned() } else { format!("{}%", terms.restocking_pct.trim()) };
    [terms.cancel_text.replace("{restocking}", &restocking), terms.payment_text.clone(), terms.contract_text.replace("{notice}", terms.notice_days.trim())]
        .into_iter()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesOrderLine {
    pub label: String,
    pub description: String,
    pub qty: f64,
    pub unit_price: f64,
    pub total: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SalesOrder {
    pub number: String,
    pub invoice_number: String,
    pub title: String,
    pub business: Option<ExtBusiness>,
    pub customer: ExtContact,
    pub in_hands: String,
    pub lines: Vec<SalesOrderLine>,
    pub subtotal: f64,
    pub discount: f64,
    pub tax: f64,
    pub total: f64,
    pub paid: f64,
    pub balance: f64,
    pub terms: Vec<String>,
}

/// The sales order for an accepted quote's invoice: what was ordered, at what price, when it is
/// needed, what is paid and due, and her terms, for the customer to sign.
pub fn sales_order(conn: &Connection, hub: &dyn HubReads, invoice_id: i64) -> Result<SalesOrder, String> {
    let invoice = hub.invoice(invoice_id)?;
    let lines: Vec<SalesOrderLine> = invoice
        .lines
        .iter()
        .filter(|line| !line.optional)
        .map(|line| SalesOrderLine { label: line.label.clone(), description: line.description.clone(), qty: line.qty, unit_price: line.unit_price, total: dollars((line.qty * cents(line.unit_price) as f64).round() as i64) })
        .collect();
    let subtotal = dollars(lines.iter().map(|line| cents(line.total)).sum());
    let in_hands: String = conn.query_row("SELECT in_hands FROM ext_fab_job WHERE invoice_id = ?1", params![invoice_id], |row| row.get(0)).optional().map_err(|e| e.to_string())?.unwrap_or_default();
    Ok(SalesOrder {
        number: format!("{}-SO", invoice.number),
        invoice_number: invoice.number.clone(),
        title: invoice.title.clone(),
        business: hub.business(invoice.business_id)?,
        customer: hub.contact(invoice.contact_id)?,
        in_hands,
        lines,
        subtotal,
        discount: invoice.discount,
        tax: invoice.extras,
        total: invoice.total,
        paid: invoice.paid,
        balance: invoice.balance,
        terms: printed(&terms(conn)?),
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Contract {
    pub id: Option<i64>,
    pub customer: String,
    pub business: String,
    pub service: String,
    pub monthly: f64,
    pub bill_day: u32,
    pub start_on: String,
    pub notice_days: Option<u32>,
    pub cancel_fee_pct: Option<f64>,
    pub cancel_requested_on: String,
    pub ends_on: String,
    pub notes: String,
    #[serde(skip_deserializing)]
    pub last_billed: String,
}

fn read_contract(row: &rusqlite::Row) -> rusqlite::Result<Contract> {
    Ok(Contract {
        id: Some(row.get(0)?),
        customer: row.get(1)?,
        business: row.get(2)?,
        service: row.get(3)?,
        monthly: dollars(row.get(4)?),
        bill_day: row.get(5)?,
        start_on: row.get(6)?,
        notice_days: Some(row.get(7)?),
        cancel_fee_pct: row.get(8)?,
        cancel_requested_on: row.get(9)?,
        ends_on: row.get(10)?,
        notes: row.get(11)?,
        last_billed: row.get::<_, Option<String>>(12)?.unwrap_or_default(),
    })
}

pub fn contracts(conn: &Connection) -> Result<Vec<Contract>, String> {
    let mut statement = conn
        .prepare(
            "SELECT c.id, c.customer, c.business, c.service, c.monthly_cents, c.bill_day, c.start_on, c.notice_days, c.cancel_fee_pct, c.cancel_requested_on, \
             c.ends_on, c.notes, (SELECT MAX(month) FROM ext_fab_contract_bill b WHERE b.contract_id = c.id) FROM ext_fab_contract c ORDER BY c.ends_on <> '', c.customer",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement.query_map([], read_contract).map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

pub fn save_contract(conn: &Connection, contract: &Contract, who: &str, now: i64) -> Result<i64, String> {
    if contract.customer.trim().is_empty() || contract.service.trim().is_empty() {
        return Err("Name the customer and the service.".to_owned());
    }
    if contract.monthly <= 0.0 {
        return Err("A monthly amount is more than zero.".to_owned());
    }
    if !(1..=28).contains(&contract.bill_day) {
        return Err("Pick a billing day from 1 to 28, so every month has it.".to_owned());
    }
    if !crate::production::is_date(&contract.start_on) {
        return Err("Give the start date as YYYY-MM-DD.".to_owned());
    }
    let defaults = terms(conn)?;
    let notice = contract.notice_days.unwrap_or_else(|| defaults.notice_days.trim().parse().unwrap_or(30));
    let fee = contract.cancel_fee_pct.or_else(|| defaults.contract_fee_pct.trim().parse().ok());
    if fee.is_some_and(|fee| !(0.0..=100.0).contains(&fee)) {
        return Err("Give the contract fee as a percent from 0 to 100.".to_owned());
    }
    match contract.id {
        Some(id) => {
            conn.execute(
                "UPDATE ext_fab_contract SET customer = ?2, business = ?3, service = ?4, monthly_cents = ?5, bill_day = ?6, start_on = ?7, notice_days = ?8, cancel_fee_pct = ?9, notes = ?10 WHERE id = ?1",
                params![id, contract.customer.trim(), contract.business.trim(), contract.service.trim(), cents(contract.monthly), contract.bill_day, contract.start_on, notice, fee, contract.notes.trim()],
            )
            .map_err(|e| e.to_string())?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO ext_fab_contract (customer, business, service, monthly_cents, bill_day, start_on, notice_days, cancel_fee_pct, notes, created_by, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![contract.customer.trim(), contract.business.trim(), contract.service.trim(), cents(contract.monthly), contract.bill_day, contract.start_on, notice, fee, contract.notes.trim(), who, now],
            )
            .map_err(|e| e.to_string())?;
            Ok(conn.last_insert_rowid())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cancellation {
    pub ends_on: String,
    pub months_left_to_bill: u32,
    pub fee: f64,
}

/// A customer asks to end a contract: it runs to the end of the notice period, and any fee she set
/// is a percent of one month.
pub fn cancel(conn: &Connection, id: i64, requested_on: &str) -> Result<Cancellation, String> {
    if !crate::production::is_date(requested_on) {
        return Err("Give the date the customer asked to cancel as YYYY-MM-DD.".to_owned());
    }
    let contract = contracts(conn)?.into_iter().find(|contract| contract.id == Some(id)).ok_or("That contract is not on file.")?;
    let notice = contract.notice_days.unwrap_or(30) as i64;
    let ends_on = crate::brief::add_days(requested_on, notice);
    conn.execute("UPDATE ext_fab_contract SET cancel_requested_on = ?2, ends_on = ?3 WHERE id = ?1", params![id, requested_on, ends_on]).map_err(|e| e.to_string())?;
    let months = months_between(requested_on, &ends_on, contract.bill_day);
    let fee = contract.cancel_fee_pct.map(|pct| (contract.monthly * pct).round() / 100.0).unwrap_or(0.0);
    Ok(Cancellation { ends_on, months_left_to_bill: months, fee })
}

/// Billing days that fall after `from` and on or before `to`.
fn months_between(from: &str, to: &str, bill_day: u32) -> u32 {
    let (mut year, mut month) = (from[..4].parse::<i32>().unwrap_or(0), from[5..7].parse::<u32>().unwrap_or(1));
    let mut count = 0;
    for _ in 0..36 {
        let day = format!("{year:04}-{month:02}-{bill_day:02}");
        if day.as_str() > to {
            break;
        }
        if day.as_str() > from {
            count += 1;
        }
        month += 1;
        if month > 12 {
            month = 1;
            year += 1;
        }
    }
    count
}

/// Contracts to bill this month: started, not ended, billing day reached, not billed for the month.
pub fn to_bill(conn: &Connection, today: &str) -> Result<Vec<Contract>, String> {
    let month = &today[..7];
    let day: u32 = today[8..10].parse().unwrap_or(1);
    Ok(contracts(conn)?
        .into_iter()
        .filter(|contract| contract.start_on.as_str() <= today)
        .filter(|contract| contract.ends_on.is_empty() || format!("{month}-{:02}", contract.bill_day) <= contract.ends_on)
        .filter(|contract| contract.bill_day <= day)
        .filter(|contract| contract.last_billed.as_str() < month)
        .collect())
}

pub fn mark_billed(conn: &Connection, id: i64, month: &str, invoice_number: &str, today: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO ext_fab_contract_bill (contract_id, month, invoice_number, billed_on) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(contract_id, month) DO UPDATE SET invoice_number = excluded.invoice_number, billed_on = excluded.billed_on",
        params![id, month, invoice_number.trim(), today],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn require_owner(ctx: &Ctx) -> Result<(), String> {
    let owner = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    match &ctx.user {
        Some(user) if user.role != owner => Err("Terms and service contracts are the owner's.".to_owned()),
        _ => Ok(()),
    }
}

fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned())
}

fn board(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let today = crate::production::local_today(input, ctx.now);
    let businesses: Vec<String> = ctx.businesses().map(|rows| rows.into_iter().map(|row| row.name).collect()).unwrap_or_default();
    let due: Vec<i64> = to_bill(ctx.conn, &today)?.into_iter().filter_map(|contract| contract.id).collect();
    let current = terms(ctx.conn)?;
    Ok(json!({ "terms": current, "printed": printed(&current), "contracts": contracts(ctx.conn)?, "toBill": due, "businesses": businesses, "today": today }))
}

pub fn run_board(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    board(ctx, input)
}

pub fn run_terms_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let terms: Terms = arg(input, "terms")?;
    save_terms(ctx.conn, &terms, &who(ctx), ctx.now)?;
    ctx.audit("ext.spend.terms_save", "ext_fab_setting", "terms")?;
    board(ctx, input)
}

pub fn run_contract_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let contract: Contract = arg(input, "contract")?;
    let id = save_contract(ctx.conn, &contract, &who(ctx), ctx.now)?;
    ctx.audit("ext.spend.contract_save", &format!("contract:{id}"), &contract.service)?;
    board(ctx, input)
}

pub fn run_contract_cancel(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let on: String = arg(input, "requestedOn")?;
    let result = cancel(ctx.conn, id, &on)?;
    ctx.audit("ext.spend.contract_cancel", &format!("contract:{id}"), &format!("ends {}", result.ends_on))?;
    let mut out = board(ctx, input)?;
    out["cancellation"] = serde_json::to_value(result).map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn run_contract_billed(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let invoice: String = opt(input, "invoiceNumber")?;
    let today = crate::production::local_today(input, ctx.now);
    mark_billed(ctx.conn, id, &today[..7], &invoice, &today)?;
    ctx.audit("ext.spend.contract_billed", &format!("contract:{id}"), &today[..7])?;
    board(ctx, input)
}

pub fn run_sales_order(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(sales_order(ctx.conn, ctx, arg(input, "id")?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};

    #[test]
    fn her_terms_print_with_her_values_and_a_plain_note_until_she_sets_them() {
        let conn = crate::money::test_db();
        assert!(printed(&terms(&conn).unwrap())[0].contains("[restocking fee not set]"));
        let mut mine = Terms { restocking_pct: "40".into(), notice_days: "45".into(), ..Terms::default() };
        save_terms(&conn, &mine, "owner", 1).unwrap();
        let lines = printed(&terms(&conn).unwrap());
        assert!(lines[0].contains("restocking fee of 40%"));
        assert!(lines[2].contains("45 days"));
        mine.restocking_pct = "140".into();
        assert!(save_terms(&conn, &mine, "owner", 2).is_err());
    }

    #[test]
    fn a_sales_order_carries_the_lines_her_terms_and_what_is_due() {
        let conn = crate::money::test_db();
        let mut option = line("SYNTHETIC rush", 1.0, 0.0, 50.0);
        option.optional = true;
        let mut job = invoice(1, "INV-0001", vec![line("SYNTHETIC tee", 24.0, 5.0, 12.0), option]);
        job.total = 288.0;
        job.balance = 288.0;
        let hub = FakeHub { invoices: vec![job], ..FakeHub::default() };
        let order = sales_order(&conn, &hub, 1).unwrap();
        assert_eq!((order.number.as_str(), order.lines.len(), order.subtotal, order.balance), ("INV-0001-SO", 1, 288.0, 288.0));
        assert_eq!(order.terms.len(), 3);
    }

    #[test]
    fn a_contract_bills_monthly_and_ending_it_runs_the_notice_and_the_fee() {
        let conn = crate::money::test_db();
        save_terms(&conn, &Terms { contract_fee_pct: "50".into(), ..Terms::default() }, "owner", 1).unwrap();
        let id = save_contract(&conn, &Contract { customer: "SYNTHETIC Tap".into(), service: "Website hosting".into(), monthly: 80.0, bill_day: 5, start_on: "2026-10-01".into(), ..Contract::default() }, "owner", 1).unwrap();
        assert!(save_contract(&conn, &Contract { customer: "X".into(), service: "Y".into(), monthly: 1.0, bill_day: 31, start_on: "2026-10-01".into(), ..Contract::default() }, "owner", 1).is_err());
        assert!(to_bill(&conn, "2026-12-04").unwrap().is_empty(), "before the billing day");
        assert_eq!(to_bill(&conn, "2026-12-16").unwrap().len(), 1);
        mark_billed(&conn, id, "2026-12", "INV-0042", "2026-12-16").unwrap();
        assert!(to_bill(&conn, "2026-12-20").unwrap().is_empty(), "billed this month");
        let end = cancel(&conn, id, "2026-12-16").unwrap();
        assert_eq!((end.ends_on.as_str(), end.months_left_to_bill, end.fee), ("2027-01-15", 1, 40.0));
        assert_eq!(to_bill(&conn, "2027-01-10").unwrap().len(), 1, "January still bills inside the notice");
        assert!(to_bill(&conn, "2027-02-10").unwrap().is_empty(), "ended");
    }
}
