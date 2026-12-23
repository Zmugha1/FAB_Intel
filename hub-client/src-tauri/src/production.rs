//! Production and delivery. Every Hub invoice that is not a follow-up is a job: on a board in the
//! owner's own steps, received and inspected line by line, delivered with a receipt that shows no
//! prices, and closed with what it really cost.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::hub::{ExtBusiness, ExtContact, ExtInvoice, HubReads};
use crate::money::{cents, dollars};
use crate::orders;

pub const PART: &str = "ext.production";
pub const PAGE: &str = "ext.production.board";
pub const MIGRATION: &str = include_str!("../migrations/006_production.sql");

/// The owner answers this on the Production page (`[[decision]]` in her answers file, contract 5c).
pub const STAGES_KEY: &str = "ext.production.stages";
/// Her steps as she saved them on the Production page.
pub const STAGES_SETTING: &str = "production.stages";
/// Used until she answers. Shown with the question so she can replace it.
pub const DEFAULT_STAGES: &[&str] = &["Art approval", "Ordered", "In production", "Received", "Delivered"];
pub const DELIVERY_HOW: &[&str] = &["hand delivered", "shipped", "picked up"];

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

/// Today as year-month-day (UTC), for the late check.
pub fn today(now: i64) -> String {
    let days = now.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn is_date(text: &str) -> bool {
    looks_like_date(text)
}

fn looks_like_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    parts.len() == 3 && parts[0].len() == 4 && parts[1].len() == 2 && parts[2].len() == 2 && parts.iter().all(|part| part.chars().all(|c| c.is_ascii_digit()))
}

/// The owner's steps in order, or the starting set until she answers.
/// Her own steps saved on this page win; then her answer to the steps question; then the start set.
pub fn stages(conn: &Connection, hub: &dyn HubReads) -> Result<Vec<String>, String> {
    let saved: Option<String> = conn.query_row("SELECT value FROM ext_fab_setting WHERE key = ?1", params![STAGES_SETTING], |row| row.get(0)).optional().map_err(err)?;
    let answer = match saved.filter(|text| !text.trim().is_empty()) {
        Some(text) => text,
        None => hub.decision(STAGES_KEY)?.unwrap_or_default(),
    };
    let mut steps: Vec<String> = Vec::new();
    for step in answer.split(',').map(str::trim).filter(|step| !step.is_empty()) {
        if !steps.iter().any(|known| known.eq_ignore_ascii_case(step)) {
            steps.push(step.to_owned());
        }
    }
    if steps.is_empty() {
        steps = DEFAULT_STAGES.iter().map(|step| (*step).to_owned()).collect();
    }
    Ok(steps)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub invoice_id: i64,
    pub number: String,
    pub customer: String,
    pub title: String,
    pub stage: String,
    pub in_hands: String,
    pub late: bool,
    pub open_pos: usize,
    pub issues: usize,
    pub delivered: bool,
    pub closed: bool,
    /// none, waiting or accepted (artwork acceptance).
    pub artwork: &'static str,
}

fn ensure(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, now: i64) -> Result<(), String> {
    let first = stages(conn, hub)?.into_iter().next().unwrap_or_default();
    conn.execute("INSERT OR IGNORE INTO ext_fab_job (invoice_id, stage, updated_at) VALUES (?1, ?2, ?3)", params![invoice_id, first, now]).map_err(err)?;
    Ok(())
}

fn card(conn: &Connection, hub: &dyn HubReads, invoice: &ExtInvoice, today: &str) -> Result<Card, String> {
    let id = invoice.id;
    let (stage, in_hands, closed_at): (String, String, Option<i64>) = conn
        .query_row("SELECT stage, in_hands, closed_at FROM ext_fab_job WHERE invoice_id = ?1", params![id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()
        .map_err(err)?
        .unwrap_or_default();
    let delivered: i64 = conn.query_row("SELECT COUNT(*) FROM ext_fab_delivery WHERE invoice_id = ?1", params![id], |row| row.get(0)).map_err(err)?;
    let issues: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ext_fab_po_receipt r JOIN ext_fab_purchase_order p ON p.id = r.po_id WHERE p.invoice_id = ?1 AND (r.qty_short > 0 OR r.qty_damaged > 0)",
            params![id],
            |row| row.get(0),
        )
        .map_err(err)?;
    let customer = hub.contact(invoice.contact_id).map(|c| if c.company.is_empty() { c.name } else { c.company }).unwrap_or_default();
    Ok(Card {
        invoice_id: id,
        number: invoice.number.clone(),
        customer,
        title: invoice.title.clone(),
        late: !in_hands.is_empty() && in_hands.as_str() < today && delivered == 0,
        stage,
        in_hands,
        open_pos: orders::rows(conn, Some(id))?.iter().filter(|po| po.status != "received").count(),
        issues: issues as usize,
        delivered: delivered > 0,
        closed: closed_at.is_some(),
        artwork: crate::artwork::status(conn, id)?,
    })
}

/// Every job behind an invoice that is not a follow-up. Closed jobs only when asked for.
pub fn board(conn: &Connection, hub: &dyn HubReads, show_closed: bool, today: &str, now: i64) -> Result<Vec<Card>, String> {
    let mut cards = Vec::new();
    for id in hub.invoice_ids()? {
        let invoice = hub.invoice(id)?;
        if invoice.parent_number.is_some() {
            continue;
        }
        ensure(conn, hub, id, now)?;
        let card = card(conn, hub, &invoice, today)?;
        if show_closed || !card.closed {
            cards.push(card);
        }
    }
    Ok(cards)
}

pub(crate) fn open_job(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, now: i64) -> Result<ExtInvoice, String> {
    let invoice = hub.invoice(invoice_id)?;
    ensure(conn, hub, invoice_id, now)?;
    let closed: Option<i64> = conn.query_row("SELECT closed_at FROM ext_fab_job WHERE invoice_id = ?1", params![invoice_id], |row| row.get(0)).map_err(err)?;
    if closed.is_some() {
        return Err("This job is closed.".to_owned());
    }
    Ok(invoice)
}

fn note(conn: &Connection, invoice_id: i64, action: &str, text: &str, who: &str, now: i64) -> Result<(), String> {
    conn.execute("INSERT INTO ext_fab_job_event (invoice_id, action, note, who, at) VALUES (?1, ?2, ?3, ?4, ?5)", params![invoice_id, action, text.trim(), who, now])
        .map_err(err)?;
    Ok(())
}

pub fn move_to(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, stage: &str, text: &str, who: &str, now: i64) -> Result<(), String> {
    open_job(conn, hub, invoice_id, now)?;
    let steps = stages(conn, hub)?;
    let Some(step) = steps.iter().find(|step| step.as_str() == stage.trim()) else {
        return Err(format!("The steps are {}.", steps.join(", ")));
    };
    conn.execute("UPDATE ext_fab_job SET stage = ?2, updated_at = ?3 WHERE invoice_id = ?1", params![invoice_id, step, now]).map_err(err)?;
    note(conn, invoice_id, &format!("moved to {step}"), text, who, now)
}

pub fn set_in_hands(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, date: &str, who: &str, now: i64) -> Result<(), String> {
    open_job(conn, hub, invoice_id, now)?;
    let date = date.trim();
    if !date.is_empty() && !looks_like_date(date) {
        return Err("Write the in-hands date as year-month-day, such as 2027-03-15.".to_owned());
    }
    conn.execute("UPDATE ext_fab_job SET in_hands = ?2, updated_at = ?3 WHERE invoice_id = ?1", params![invoice_id, date, now]).map_err(err)?;
    note(conn, invoice_id, "in-hands date", date, who, now)
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Received {
    /// The purchase order line, counted from 0.
    pub line: usize,
    pub good: f64,
    pub short: f64,
    pub damaged: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptLine {
    pub label: String,
    pub ordered: f64,
    pub good: f64,
    pub short: f64,
    pub damaged: f64,
    pub note: String,
    pub received_on: String,
    pub recorded_by: String,
}

/// Records what came in on a purchase order, line by line, and marks it received.
pub fn receive(conn: &Connection, hub: &dyn HubReads, po_id: i64, lines: &[Received], text: &str, received_on: &str, who: &str, now: i64) -> Result<i64, String> {
    let po = orders::get(conn, po_id)?;
    open_job(conn, hub, po.invoice_id, now)?;
    if lines.is_empty() {
        return Err("Count at least one line.".to_owned());
    }
    if !looks_like_date(received_on.trim()) {
        return Err("Write the date received as year-month-day.".to_owned());
    }
    for line in lines {
        if line.line >= po.lines.len() {
            return Err("That line is not on the purchase order.".to_owned());
        }
        if line.good < 0.0 || line.short < 0.0 || line.damaged < 0.0 {
            return Err("Counts cannot be below zero.".to_owned());
        }
    }
    for line in lines {
        conn.execute(
            "INSERT INTO ext_fab_po_receipt (po_id, position, qty_good, qty_short, qty_damaged, note, received_on, recorded_by, recorded_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![po_id, line.line as i64, line.good, line.short, line.damaged, text.trim(), received_on.trim(), who, now],
        )
        .map_err(err)?;
    }
    orders::mark(conn, po_id, "received", now)?;
    note(conn, po.invoice_id, &format!("received {}", po.number), text, who, now)?;
    Ok(po.invoice_id)
}

pub fn receipts(conn: &Connection, po_id: i64) -> Result<Vec<ReceiptLine>, String> {
    let mut statement = conn
        .prepare(
            "SELECT l.label, l.qty, r.qty_good, r.qty_short, r.qty_damaged, r.note, r.received_on, r.recorded_by \
             FROM ext_fab_po_receipt r JOIN ext_fab_po_line l ON l.po_id = r.po_id AND l.position = r.position WHERE r.po_id = ?1 ORDER BY r.id",
        )
        .map_err(err)?;
    let rows = statement
        .query_map(params![po_id], |row| {
            Ok(ReceiptLine {
                label: row.get(0)?,
                ordered: row.get(1)?,
                good: row.get(2)?,
                short: row.get(3)?,
                damaged: row.get(4)?,
                note: row.get(5)?,
                received_on: row.get(6)?,
                recorded_by: row.get(7)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Delivery {
    pub id: i64,
    pub number: String,
    pub delivered_on: String,
    pub how: String,
    pub tracking: String,
    pub received_by: String,
    pub note: String,
}

/// Records a delivery, numbered after the invoice: INV-0001-D1, D2 for a split delivery.
pub fn deliver(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, delivery: &Delivery, who: &str, now: i64) -> Result<i64, String> {
    let invoice = open_job(conn, hub, invoice_id, now)?;
    if !looks_like_date(delivery.delivered_on.trim()) {
        return Err("Write the delivery date as year-month-day.".to_owned());
    }
    if !DELIVERY_HOW.contains(&delivery.how.as_str()) {
        return Err(format!("A delivery is {}.", DELIVERY_HOW.join(", ")));
    }
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM ext_fab_delivery WHERE invoice_id = ?1", params![invoice_id], |row| row.get(0)).map_err(err)?;
    let number = format!("{}-D{}", invoice.number, count + 1);
    conn.execute(
        "INSERT INTO ext_fab_delivery (number, invoice_id, delivered_on, how, tracking, received_by, note, recorded_by, recorded_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![number, invoice_id, delivery.delivered_on.trim(), delivery.how, delivery.tracking.trim(), delivery.received_by.trim(), delivery.note.trim(), who, now],
    )
    .map_err(err)?;
    let id = conn.last_insert_rowid();
    note(conn, invoice_id, &format!("delivered {number}"), &delivery.note, who, now)?;
    Ok(id)
}

fn deliveries(conn: &Connection, invoice_id: i64) -> Result<Vec<Delivery>, String> {
    let mut statement = conn
        .prepare("SELECT id, number, delivered_on, how, tracking, received_by, note FROM ext_fab_delivery WHERE invoice_id = ?1 ORDER BY id")
        .map_err(err)?;
    let rows = statement
        .query_map(params![invoice_id], |row| {
            Ok(Delivery { id: row.get(0)?, number: row.get(1)?, delivered_on: row.get(2)?, how: row.get(3)?, tracking: row.get(4)?, received_by: row.get(5)?, note: row.get(6)? })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// What the customer signs or keeps: items and quantities, never a price or a cost.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryCopy {
    pub number: String,
    pub invoice_number: String,
    pub title: String,
    pub business: Option<ExtBusiness>,
    pub customer: ExtContact,
    pub delivered_on: String,
    pub how: String,
    pub tracking: String,
    pub received_by: String,
    pub note: String,
    pub items: Vec<(String, f64)>,
}

pub fn delivery_copy(conn: &Connection, hub: &dyn HubReads, delivery_id: i64) -> Result<DeliveryCopy, String> {
    let invoice_id: i64 = conn
        .query_row("SELECT invoice_id FROM ext_fab_delivery WHERE id = ?1", params![delivery_id], |row| row.get(0))
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That delivery is not in the list.".to_owned())?;
    let delivery = deliveries(conn, invoice_id)?.into_iter().find(|item| item.id == delivery_id).ok_or_else(|| "That delivery is not in the list.".to_owned())?;
    let invoice = hub.invoice(invoice_id)?;
    Ok(DeliveryCopy {
        number: delivery.number,
        invoice_number: invoice.number,
        title: invoice.title,
        business: hub.business(invoice.business_id)?,
        customer: hub.contact(invoice.contact_id)?,
        delivered_on: delivery.delivered_on,
        how: delivery.how,
        tracking: delivery.tracking,
        received_by: delivery.received_by,
        note: delivery.note,
        items: invoice.lines.iter().filter(|line| line.kind != "fee").map(|line| (line.label.clone(), line.qty)).collect(),
    })
}

pub fn add_cost(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, label: &str, amount: f64, who: &str, now: i64) -> Result<(), String> {
    add_cost_in(conn, hub, invoice_id, label, amount, "additional", who, now)
}

/// An extra cost in the job cost tracker column it belongs in (tracker::COST_CATEGORIES).
#[allow(clippy::too_many_arguments)]
pub fn add_cost_in(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, label: &str, amount: f64, category: &str, who: &str, now: i64) -> Result<(), String> {
    if !crate::tracker::COST_CATEGORIES.iter().any(|(id, _)| *id == category) {
        return Err("Pick which column of the job cost tracker this cost goes in.".to_owned());
    }
    open_job(conn, hub, invoice_id, now)?;
    if label.trim().is_empty() {
        return Err("Name the cost, such as freight or a reprint.".to_owned());
    }
    if amount <= 0.0 {
        return Err("A cost is more than zero.".to_owned());
    }
    conn.execute(
        "INSERT INTO ext_fab_job_cost (invoice_id, label, amount_cents, recorded_by, recorded_at, category) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![invoice_id, label.trim(), cents(amount), who, now, category],
    )
    .map_err(err)?;
    note(conn, invoice_id, &format!("cost added: {}", label.trim()), "", who, now)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobCost {
    /// The lines of this invoice and its follow-ups at their price, less their discounts, before tax.
    pub price: f64,
    /// The cost the quote carried.
    pub priced_cost: f64,
    pub po_cost: f64,
    /// Lines on no purchase order, at their invoice cost.
    pub other_line_cost: f64,
    pub extra_costs: Vec<(String, f64)>,
    pub actual_cost: f64,
    pub gross_profit: f64,
    pub gross_margin: Option<f64>,
}

fn line_sum(invoice: &ExtInvoice, price: bool) -> i64 {
    invoice.lines.iter().map(|line| (line.qty * cents(if price { line.unit_price } else { line.unit_cost }) as f64).round() as i64).sum()
}

pub fn job_cost(conn: &Connection, hub: &dyn HubReads, invoice_id: i64) -> Result<JobCost, String> {
    let invoice = hub.invoice(invoice_id)?;
    let mut price = line_sum(&invoice, true) - cents(invoice.discount);
    let mut priced_cost = line_sum(&invoice, false);
    for id in hub.invoice_ids()? {
        let follow = hub.invoice(id)?;
        if follow.parent_number.as_deref() == Some(invoice.number.as_str()) {
            price += line_sum(&follow, true) - cents(follow.discount);
            priced_cost += line_sum(&follow, false);
        }
    }
    let pos = orders::rows(conn, Some(invoice_id))?;
    let po_cost: i64 = pos.iter().map(|po| cents(po.cost)).sum();
    let mut covered: Vec<i64> = Vec::new();
    for po in &pos {
        covered.extend(orders::get(conn, po.id)?.lines.iter().map(|line| line.invoice_line));
    }
    let other_line_cost: i64 = invoice
        .lines
        .iter()
        .enumerate()
        .filter(|(index, _)| !covered.contains(&(*index as i64)))
        .map(|(_, line)| (cents(line.unit_cost) as f64 * line.qty).round() as i64)
        .sum();
    let mut statement = conn.prepare("SELECT label, amount_cents FROM ext_fab_job_cost WHERE invoice_id = ?1 ORDER BY id").map_err(err)?;
    let extras: Vec<(String, i64)> = statement
        .query_map(params![invoice_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let actual = po_cost + other_line_cost + extras.iter().map(|(_, amount)| amount).sum::<i64>();
    let profit = price - actual;
    Ok(JobCost {
        price: dollars(price),
        priced_cost: dollars(priced_cost),
        po_cost: dollars(po_cost),
        other_line_cost: dollars(other_line_cost),
        extra_costs: extras.into_iter().map(|(label, amount)| (label, dollars(amount))).collect(),
        actual_cost: dollars(actual),
        gross_profit: dollars(profit),
        gross_margin: if price == 0 { None } else { Some(profit as f64 / price as f64) },
    })
}

/// Closes a job once something is delivered. Nothing on a closed job changes after.
pub fn close(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, who: &str, now: i64) -> Result<JobCost, String> {
    open_job(conn, hub, invoice_id, now)?;
    if deliveries(conn, invoice_id)?.is_empty() {
        return Err("Record the delivery before closing the job.".to_owned());
    }
    conn.execute("UPDATE ext_fab_job SET closed_at = ?2, closed_by = ?3, updated_at = ?2 WHERE invoice_id = ?1", params![invoice_id, now, who]).map_err(err)?;
    let cost = job_cost(conn, hub, invoice_id)?;
    note(conn, invoice_id, "closed", &format!("actual cost {:.2}, gross profit {:.2}", cost.actual_cost, cost.gross_profit), who, now)?;
    Ok(cost)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoReceived {
    pub po: orders::PurchaseOrder,
    pub receipts: Vec<ReceiptLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobEvent {
    pub action: String,
    pub note: String,
    pub who: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub card: Card,
    pub stages: Vec<String>,
    pub purchase_orders: Vec<PoReceived>,
    pub deliveries: Vec<Delivery>,
    pub cost: JobCost,
    pub events: Vec<JobEvent>,
}

pub fn job(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, today: &str, now: i64) -> Result<Job, String> {
    let invoice = hub.invoice(invoice_id)?;
    ensure(conn, hub, invoice_id, now)?;
    let mut purchase_orders = Vec::new();
    for row in orders::rows(conn, Some(invoice_id))?.into_iter().rev() {
        purchase_orders.push(PoReceived { po: orders::get(conn, row.id)?, receipts: receipts(conn, row.id)? });
    }
    let mut statement = conn.prepare("SELECT action, note, who, at FROM ext_fab_job_event WHERE invoice_id = ?1 ORDER BY id").map_err(err)?;
    let events = statement
        .query_map(params![invoice_id], |row| Ok(JobEvent { action: row.get(0)?, note: row.get(1)?, who: row.get(2)?, at: row.get(3)? }))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(Job {
        card: card(conn, hub, &invoice, today)?,
        stages: stages(conn, hub)?,
        purchase_orders,
        deliveries: deliveries(conn, invoice_id)?,
        cost: job_cost(conn, hub, invoice_id)?,
        events,
    })
}

// Client commands (extension contract section 4).
use crate::cmd::{arg, opt, out, Ctx};
use serde_json::{json, Value};

/// The person's name, for the job history people read. The Hub's audit log keeps their id.
fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned())
}

/// The day on the person's own computer when the screen sends it, so late and overdue follow
/// local time. Otherwise the day in UTC.
pub fn local_today(input: &Value, now: i64) -> String {
    match input.get("today").and_then(Value::as_str) {
        Some(day) if looks_like_date(day) => day.to_owned(),
        _ => today(now),
    }
}

fn view(ctx: &Ctx, input: &Value, invoice_id: i64) -> Result<Value, String> {
    out(job(ctx.conn, ctx, invoice_id, &local_today(input, ctx.now), ctx.now)?)
}

pub fn run_board(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let show_closed: bool = opt(input, "showClosed")?;
    let saved: Option<String> = ctx.conn.query_row("SELECT value FROM ext_fab_setting WHERE key = ?1", params![STAGES_SETTING], |row| row.get(0)).optional().map_err(err)?;
    let answered = saved.is_some_and(|text| !text.trim().is_empty()) || ctx.decision(STAGES_KEY)?.is_some_and(|answer| !answer.trim().is_empty());
    Ok(json!({
        "cards": board(ctx.conn, ctx, show_closed, &local_today(input, ctx.now), ctx.now)?,
        "stages": stages(ctx.conn, ctx)?,
        "deliveryHow": DELIVERY_HOW,
        "defaultStages": !answered,
    }))
}

/// The owner saves her own steps, in order, comma separated. Jobs already on a step keep it.
pub fn save_stages(conn: &Connection, text: &str, who: &str, now: i64) -> Result<Vec<String>, String> {
    let mut steps: Vec<String> = Vec::new();
    for step in text.split([',', '\n']).map(str::trim).filter(|step| !step.is_empty()) {
        if step.len() > 40 {
            return Err(format!("{step} is long for a step name. Keep each under 40 characters."));
        }
        if !steps.iter().any(|known| known.eq_ignore_ascii_case(step)) {
            steps.push(step.to_owned());
        }
    }
    if steps.len() < 2 {
        return Err("Give at least two steps, in order, separated by commas.".to_owned());
    }
    conn.execute(
        "INSERT INTO ext_fab_setting (key, value, updated_by, updated_at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(key) DO UPDATE SET value = ?2, updated_by = ?3, updated_at = ?4",
        params![STAGES_SETTING, steps.join(", "), who, now],
    )
    .map_err(err)?;
    Ok(steps)
}

pub fn run_stages_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let owner = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    if ctx.user.as_ref().is_some_and(|user| user.role != owner) {
        return Err("The owner sets the production steps.".to_owned());
    }
    let text: String = arg(input, "steps")?;
    let who = ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned());
    let steps = save_stages(ctx.conn, &text, &who, ctx.now)?;
    ctx.audit("ext.production.stages_save", "ext_fab_setting", &steps.join(", "))?;
    run_board(ctx, input)
}

pub fn run_get(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    view(ctx, input, arg(input, "id")?)
}

pub fn run_move(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let stage: String = arg(input, "stage")?;
    let text: String = opt(input, "note")?;
    move_to(ctx.conn, ctx, id, &stage, &text, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.move", &format!("invoice:{id}"), &stage)?;
    view(ctx, input, id)
}

pub fn run_in_hands(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let date: String = opt(input, "date")?;
    set_in_hands(ctx.conn, ctx, id, &date, &who(ctx), ctx.now)?;
    view(ctx, input, id)
}

pub fn run_receive(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let po_id: i64 = arg(input, "poId")?;
    let lines: Vec<Received> = arg(input, "lines")?;
    let text: String = opt(input, "note")?;
    let on: String = arg(input, "receivedOn")?;
    let invoice_id = receive(ctx.conn, ctx, po_id, &lines, &text, &on, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.receive", &format!("po:{po_id}"), &on)?;
    view(ctx, input, invoice_id)
}

/// Her rule: customers pay in full before merchandise is delivered. A delivery on an invoice with a
/// balance is held; the owner may release it with a reason, which is kept on the delivery.
pub fn deliver_checked(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, delivery: &Delivery, owner: bool, release: &str, who: &str, now: i64) -> Result<i64, String> {
    let invoice = hub.invoice(invoice_id)?;
    let unpaid = invoice.balance > 0.005;
    if unpaid && release.trim().is_empty() {
        return Err(format!("Held: {} still has {} to pay. Customers pay in full before delivery. The owner can release it with a reason.", invoice.number, crate::brief::money_text(invoice.balance)));
    }
    if unpaid && !owner {
        return Err("Only the owner releases a delivery before the invoice is paid.".to_owned());
    }
    let id = deliver(conn, hub, invoice_id, delivery, who, now)?;
    if unpaid {
        conn.execute("UPDATE ext_fab_delivery SET released_unpaid = ?2 WHERE id = ?1", params![id, format!("{} by {who}", release.trim())]).map_err(err)?;
        note(conn, invoice_id, "released before payment", release.trim(), who, now)?;
    }
    Ok(id)
}

pub fn run_deliver(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let delivery: Delivery = arg(input, "delivery")?;
    let release: String = opt(input, "release")?;
    let owner_role = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    let owner = ctx.user.as_ref().map_or(true, |user| user.role == owner_role);
    let made = deliver_checked(ctx.conn, ctx, id, &delivery, owner, &release, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.deliver", &format!("delivery:{made}"), &delivery.how)?;
    view(ctx, input, id)
}

pub fn run_delivery_copy(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(delivery_copy(ctx.conn, ctx, arg(input, "id")?)?)
}

pub fn run_cost_add(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let label: String = arg(input, "label")?;
    let amount: f64 = arg(input, "amount")?;
    let category: String = crate::cmd::opt(input, "category")?;
    let category = if category.is_empty() { "additional".to_owned() } else { category };
    add_cost_in(ctx.conn, ctx, id, &label, amount, &category, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.cost_add", &format!("invoice:{id}"), &format!("{label} ${amount:.2}"))?;
    view(ctx, input, id)
}

pub fn run_close(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    close(ctx.conn, ctx, id, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.close", &format!("invoice:{id}"), "closed")?;
    view(ctx, input, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};
    use crate::orders::Assignment;
    use crate::money::test_db;

    fn hub() -> FakeHub {
        let mut fee = line("Rush", 1.0, 0.0, 50.0);
        fee.kind = "fee".to_owned();
        let mut follow = invoice(2, "INV-0001-F1", vec![line("Shipping", 1.0, 30.0, 30.0)]);
        follow.parent_number = Some("INV-0001".to_owned());
        FakeHub {
            invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC polo", 48.0, 12.5, 18.0), line("Embroidery run", 48.0, 4.75, 7.0), fee]), follow],
            ..FakeHub::default()
        }
    }

    #[test]
    fn today_reads_the_calendar_date() {
        assert_eq!(today(0), "1970-01-01");
        assert_eq!(today(1_798_675_200), "2026-12-31");
    }

    #[test]
    fn the_board_uses_her_steps_once_she_answers_and_skips_follow_ups() {
        let conn = crate::money::test_db();
        let hub = hub();
        assert_eq!(stages(&test_db(), &hub).unwrap(), DEFAULT_STAGES);
        hub.answers.borrow_mut().insert(STAGES_KEY.to_owned(), "Proof, Order blanks, Decorate, Deliver, Proof".to_owned());
        assert_eq!(stages(&test_db(), &hub).unwrap(), vec!["Proof", "Order blanks", "Decorate", "Deliver"]);
        let own = test_db();
        assert!(save_stages(&own, "Only one", "o", 1).is_err());
        assert_eq!(save_stages(&own, "Art, Order, Art, Decorate\nShip", "o", 1).unwrap(), vec!["Art", "Order", "Decorate", "Ship"]);
        assert_eq!(stages(&own, &hub).unwrap(), vec!["Art", "Order", "Decorate", "Ship"], "her saved steps win over the answer");
        let cards = board(&conn, &hub, false, "2027-01-01", 1).unwrap();
        assert_eq!(cards.len(), 1, "the follow-up invoice is not its own job");
        assert_eq!((cards[0].stage.as_str(), cards[0].customer.as_str()), ("Proof", "SYNTHETIC Tap"));
        assert!(move_to(&conn, &hub, 1, "Shipped", "", "staff", 2).is_err());
        move_to(&conn, &hub, 1, "Decorate", "at the decorator", "staff", 2).unwrap();
        assert_eq!(board(&conn, &hub, false, "2027-01-01", 3).unwrap()[0].stage, "Decorate");
    }

    #[test]
    fn a_job_past_its_in_hands_date_and_not_delivered_is_late() {
        let conn = crate::money::test_db();
        let hub = hub();
        assert!(set_in_hands(&conn, &hub, 1, "March 3", "staff", 1).is_err());
        set_in_hands(&conn, &hub, 1, "2027-03-03", "staff", 1).unwrap();
        assert!(!board(&conn, &hub, false, "2027-03-03", 2).unwrap()[0].late);
        assert!(board(&conn, &hub, false, "2027-03-04", 2).unwrap()[0].late);
        deliver(&conn, &hub, 1, &Delivery { delivered_on: "2027-03-05".to_owned(), how: "hand delivered".to_owned(), ..Delivery::default() }, "staff", 3).unwrap();
        assert!(!board(&conn, &hub, false, "2027-03-06", 4).unwrap()[0].late);
    }

    #[test]
    fn receiving_counts_each_line_and_flags_short_or_damaged() {
        let conn = crate::money::test_db();
        let hub = hub();
        let pos = orders::make(&conn, &hub, 1, &[Assignment { line: 0, vendor: "SYNTHETIC Supplier".to_owned() }], "", "staff", 1).unwrap();
        assert!(receive(&conn, &hub, pos[0].id, &[Received { line: 3, good: 1.0, ..Received::default() }], "", "2027-01-02", "staff", 2).is_err());
        receive(&conn, &hub, pos[0].id, &[Received { line: 0, good: 46.0, short: 0.0, damaged: 2.0 }], "2 with a flaw", "2027-01-02", "staff", 2).unwrap();
        let card = &board(&conn, &hub, false, "2027-01-02", 3).unwrap()[0];
        assert_eq!((card.issues, card.open_pos), (1, 0));
        let lines = receipts(&conn, pos[0].id).unwrap();
        assert_eq!((lines[0].ordered, lines[0].good, lines[0].damaged), (48.0, 46.0, 2.0));
    }

    #[test]
    fn the_delivery_receipt_lists_items_without_fees_or_prices() {
        let conn = crate::money::test_db();
        let hub = hub();
        assert!(deliver(&conn, &hub, 1, &Delivery { delivered_on: "2027-01-05".to_owned(), how: "by drone".to_owned(), ..Delivery::default() }, "staff", 1).is_err());
        let id = deliver(&conn, &hub, 1, &Delivery { delivered_on: "2027-01-05".to_owned(), how: "shipped".to_owned(), tracking: "SYNTHETIC1".to_owned(), ..Delivery::default() }, "staff", 1).unwrap();
        let copy = delivery_copy(&conn, &hub, id).unwrap();
        assert_eq!(copy.number, "INV-0001-D1");
        assert_eq!(copy.items, vec![("SYNTHETIC polo".to_owned(), 48.0), ("Embroidery run".to_owned(), 48.0)]);
        let text = serde_json::to_string(&copy).unwrap();
        assert!(!text.contains("12.5") && !text.contains("18.0") && !text.to_lowercase().contains("cost"));
    }

    #[test]
    fn job_cost_counts_purchase_orders_uncovered_lines_follow_ups_and_extra_costs() {
        let conn = crate::money::test_db();
        let hub = hub();
        orders::make(&conn, &hub, 1, &[Assignment { line: 0, vendor: "SYNTHETIC Supplier".to_owned() }], "", "staff", 1).unwrap();
        add_cost(&conn, &hub, 1, "Freight", 25.0, "staff", 2).unwrap();
        assert!(add_cost(&conn, &hub, 1, "", 5.0, "staff", 2).is_err());
        let cost = job_cost(&conn, &hub, 1).unwrap();
        // Price: 48 x 18 + 48 x 7 + 50 rush + 30 follow-up shipping = 1280.
        assert_eq!(cost.price, 1280.0);
        // Cost: PO 48 x 12.50 = 600; embroidery 48 x 4.75 = 228 and rush 0 on no PO; freight 25.
        assert_eq!((cost.po_cost, cost.other_line_cost, cost.actual_cost), (600.0, 228.0, 853.0));
        assert_eq!(cost.gross_profit, 427.0);
        assert!(close(&conn, &hub, 1, "owner", 3).is_err(), "deliver first");
        deliver(&conn, &hub, 1, &Delivery { delivered_on: "2027-01-05".to_owned(), how: "picked up".to_owned(), ..Delivery::default() }, "staff", 4).unwrap();
        close(&conn, &hub, 1, "owner", 5).unwrap();
        assert!(add_cost(&conn, &hub, 1, "Late fee", 5.0, "staff", 6).is_err(), "closed");
        assert!(board(&conn, &hub, false, "2027-01-06", 7).unwrap().is_empty());
        assert_eq!(board(&conn, &hub, true, "2027-01-06", 7).unwrap().len(), 1);
        assert_eq!(orders::vendors(&conn).unwrap(), Vec::<String>::new());
    }
}
