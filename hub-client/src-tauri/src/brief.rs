//! Morning Brief (agreement module 1.6). One list of what needs a person today, built from the
//! records as they stand: quotes waiting or sent, invoices with a balance, purchase orders not yet
//! confirmed, and jobs that are late or have a receiving problem. Nothing here is estimated.

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;

use crate::cmd::{out, Ctx};
use crate::hub::HubReads;
use crate::production;

pub const PART: &str = "ext.brief";
pub const PAGE: &str = "ext.brief.board";
pub const GUIDE_PAGE: &str = "ext.brief.guide";

const DAY: i64 = 86_400;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// warn: act today. hold: waiting on someone. ok: good news.
    pub tone: &'static str,
    pub title: String,
    pub detail: String,
    /// The page the line opens.
    pub go: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Brief {
    pub date: String,
    pub open_quotes: f64,
    pub pos_in_motion: usize,
    pub receivables: f64,
    pub late_jobs: usize,
    pub items: Vec<Item>,
}

/// A YYYY-MM-DD date moved by some days. The date itself when it cannot be read.
pub fn add_days(date: &str, days: i64) -> String {
    day_number(date).map(|day| crate::sheet::excel_day((day + days + 25_569) as f64)).unwrap_or_else(|| date.to_owned())
}

/// Days since the Unix epoch for a YYYY-MM-DD date.
fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn plural(count: i64, word: &str) -> String {
    if count == 1 { format!("1 {word}") } else { format!("{count} {word}s") }
}

fn customer(hub: &dyn HubReads, contact_id: Option<i64>) -> String {
    match contact_id.and_then(|id| hub.contact(id).ok()) {
        Some(contact) if !contact.company.trim().is_empty() => contact.company,
        Some(contact) => contact.name,
        None => "No customer named".to_owned(),
    }
}

pub fn build(conn: &Connection, hub: &dyn HubReads, approver: bool, today: &str, now: i64) -> Result<Brief, String> {
    let today = today.to_owned();
    let today_number = day_number(&today).unwrap_or(now / DAY);
    let mut items = Vec::new();

    let mut open_quotes = 0.0;
    for id in hub.quote_ids()? {
        let quote = hub.quote(id)?;
        let who = customer(hub, quote.contact_id);
        match quote.status.as_str() {
            "draft" | "approved" => open_quotes += quote.total,
            "waiting" => {
                open_quotes += quote.total;
                items.push(Item {
                    tone: "warn",
                    title: if approver { format!("Approve quote {}, {who}", quote.number) } else { format!("Quote {} is with the owner, {who}", quote.number) },
                    detail: format!("{} total. Waiting for approval.", money(quote.total)),
                    go: "quotes",
                });
            }
            "sent" => {
                open_quotes += quote.total;
                let days = quote.sent_at.map(|at| (now - at).max(0) / DAY).unwrap_or(0);
                items.push(Item {
                    tone: "hold",
                    title: format!("Follow up: quote {}, {who}", quote.number),
                    detail: format!("Sent {} ago. No answer recorded yet.", plural(days, "day")),
                    go: "quotes",
                });
            }
            _ => {}
        }
    }

    let mut receivables = 0.0;
    for id in hub.invoice_ids()? {
        let invoice = hub.invoice(id)?;
        if invoice.balance <= 0.004 {
            continue;
        }
        receivables += invoice.balance;
        let who = customer(hub, Some(invoice.contact_id));
        let overdue = day_number(&invoice.due_date).map(|due| today_number - due).filter(|days| *days > 0);
        let (tone, detail) = match (overdue, invoice.due_date.is_empty()) {
            (Some(days), _) => ("warn", format!("{} due, overdue {}.", money(invoice.balance), plural(days, "day"))),
            (None, true) => ("hold", format!("{} due. No due date set.", money(invoice.balance))),
            (None, false) => ("hold", format!("{} due {}.", money(invoice.balance), invoice.due_date)),
        };
        items.push(Item { tone, title: format!("Invoice {}, {who}", invoice.number), detail, go: "invoices" });
    }

    let mut statement = conn
        .prepare("SELECT number, vendor, status, updated_at, approved_by FROM ext_fab_purchase_order WHERE status IN ('draft', 'sent', 'confirmed') ORDER BY id")
        .map_err(|error| error.to_string())?;
    let pos: Vec<(String, String, String, i64, String)> = statement
        .query_map(params![], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())?;
    let pos_in_motion = pos.len();
    for (number, vendor, status, updated_at, approved_by) in &pos {
        let days = (now - updated_at).max(0) / DAY;
        match status.as_str() {
            // Waiting for her approval: the owner sees "Approve" below; staff see it is waiting.
            "draft" if approved_by.is_empty() => {
                if !approver {
                    items.push(Item { tone: "hold", title: format!("{number} waits for approval"), detail: format!("To {vendor}. The owner approves it before it is sent."), go: "ext.orders.board" });
                }
            }
            "draft" => items.push(Item { tone: "hold", title: format!("Send {number} to {vendor}"), detail: "Still a draft. Nothing has gone to the vendor.".to_owned(), go: "ext.orders.board" }),
            "sent" => items.push(Item { tone: "hold", title: format!("Confirm {number} with {vendor}"), detail: format!("Sent {} ago, not confirmed yet.", plural(days, "day")), go: "ext.orders.board" }),
            _ => {}
        }
    }

    let mut late_jobs = 0;
    for card in production::board(conn, hub, false, &today, now)? {
        if card.late {
            late_jobs += 1;
            items.push(Item { tone: "warn", title: format!("Late: {}, {}", card.number, card.customer), detail: format!("In-hands date {} has passed. Step: {}.", card.in_hands, card.stage), go: "ext.production.board" });
        }
        if card.issues > 0 {
            items.push(Item { tone: "warn", title: format!("Receiving problem: {}, {}", card.number, card.customer), detail: format!("{} with short or damaged goods.", plural(card.issues as i64, "purchase order")), go: "ext.production.board" });
        }
    }

    // Purchase orders waiting for her approval, and service contracts to bill this month.
    if approver {
        for po in crate::orders::rows(conn, None)?.into_iter().filter(|po| po.status == "draft" && po.approved_by.is_empty()) {
            items.push(Item { tone: "hold", title: format!("Approve {} to {}", po.number, po.vendor), detail: format!("{} at cost. It goes to the vendor once you approve it.", money(po.cost)), go: "ext.orders.board" });
        }
        for contract in crate::rules::to_bill(conn, &today)? {
            items.push(Item { tone: "hold", title: format!("Bill {}: {}", contract.customer, contract.service), detail: format!("{} for {}. Day {} of the month.", money(contract.monthly), &today[..7], contract.bill_day), go: "ext.spend.rules" });
        }
    }
    // Payments the business owes, due this week or overdue. The owner's own list.
    if approver {
        for (payable, overdue) in crate::spend::due_soon(conn, &today, 7)? {
            let detail = format!("{} due {}{}.", money(payable.amount), payable.due_on, if payable.what.is_empty() { String::new() } else { format!(", {}", payable.what) });
            items.push(Item { tone: if overdue { "warn" } else { "hold" }, title: format!("{}Pay {}", if overdue { "Overdue: " } else { "" }, payable.payee), detail, go: "ext.spend.board" });
        }
    }

    // Her connected apps: payments to place, mail not on a job, new files, and any that failed.
    if approver {
        let waiting = crate::payments::waiting_count(conn)?;
        if waiting > 0 {
            items.push(Item { tone: "hold", title: format!("{} to put on invoices", plural(waiting, "card payment")), detail: "From Stripe or Square, with no invoice number in the description.".to_owned(), go: "ext.connect.payments" });
        }
        let unfiled: i64 = conn.query_row("SELECT COUNT(*) FROM ext_fab_mail WHERE invoice_id IS NULL AND direction = 'in' AND sent_at > ?1", rusqlite::params![now - 7 * DAY], |r| r.get(0)).map_err(|e| e.to_string())?;
        if unfiled > 0 {
            items.push(Item { tone: "hold", title: format!("{} this week not on a job", plural(unfiled, "email")), detail: "File each on its job, or leave it.".to_owned(), go: "ext.connect.mail" });
        }
        let files = crate::folders::new_count(conn)?;
        if files > 0 {
            items.push(Item { tone: "hold", title: format!("{} in your Drive folders", plural(files, "new file")), detail: "Import the spreadsheets or skip them.".to_owned(), go: "ext.connect.board" });
        }
        for c in crate::connect::list(conn)?.into_iter().filter(|c| c.last_run.is_some() && !c.last_ok) {
            items.push(Item { tone: "warn", title: format!("{} is not connected", c.label), detail: c.last_result.clone(), go: "ext.connect.board" });
        }
    }

    items.sort_by_key(|item| match item.tone { "warn" => 0, "hold" => 1, _ => 2 });
    Ok(Brief { date: today, open_quotes: round(open_quotes), pos_in_motion, receivables: round(receivables), late_jobs, items })
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

pub fn money_text(value: f64) -> String {
    money(value)
}

fn money(value: f64) -> String {
    let cents = (value * 100.0).round() as i64;
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("${grouped}.{:02}", cents % 100)
}

/// The How to use page: which version to show.
pub fn run_guide(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    let approver_role = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    let owner = ctx.user.as_ref().map_or(true, |user| user.role == approver_role);
    Ok(serde_json::json!({ "owner": owner }))
}

pub fn run_today(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let approver_role = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    let approver = ctx.user.as_ref().map_or(true, |user| user.role == approver_role);
    let mut brief = build(ctx.conn, ctx, approver, &production::local_today(input, ctx.now), ctx.now)?;
    if approver {
        let (last, good) = ctx.last_backup()?;
        if let Some((title, detail)) = crate::checks::backup_warning(last.as_ref(), good, ctx.now) {
            brief.items.insert(0, Item { tone: "warn", title, detail, go: "ext.connect.board" });
        }
    }
    out(brief)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, quote, FakeHub};
    use crate::money::test_db;

    const NOW: i64 = 1_765_800_000; // 2025-12-15

    #[test]
    fn dates_count_days() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_number(&production::today(NOW)), Some(NOW / DAY));
        assert_eq!(day_number("not a date"), None);
        assert_eq!(money(1234.5), "$1,234.50");
    }

    #[test]
    fn the_brief_lists_what_waits_on_a_person_and_counts_from_the_records() {
        let conn = test_db();
        let mut overdue = invoice(1, "INV-0001", vec![line("SYNTHETIC polo", 10.0, 5.0, 10.0)]);
        overdue.due_date = "2025-12-01".to_owned();
        let mut paid = invoice(2, "INV-0002", vec![line("SYNTHETIC cap", 1.0, 1.0, 2.0)]);
        paid.balance = 0.0;
        let hub = FakeHub {
            invoices: vec![overdue, paid],
            quotes: vec![
                quote(1, "Q-0001", "waiting", 3920.0, None),
                quote(2, "Q-0002", "sent", 865.0, Some(NOW - 3 * DAY)),
                quote(3, "Q-0003", "won", 500.0, None),
            ],
            ..Default::default()
        };
        conn.execute(
            "INSERT INTO ext_fab_purchase_order (number, invoice_id, invoice_number, vendor, status, created_at, updated_at) VALUES ('INV-0001-PO1', 1, 'INV-0001', 'SYNTHETIC Vendor', 'sent', ?1, ?1)",
            params![NOW - 2 * DAY],
        )
        .unwrap();
        let brief = build(&conn, &hub, true, &production::today(NOW), NOW).unwrap();
        assert_eq!(brief.open_quotes, 4785.0);
        assert_eq!(brief.receivables, 100.0);
        assert_eq!(brief.pos_in_motion, 1);
        let titles: Vec<&str> = brief.items.iter().map(|item| item.title.as_str()).collect();
        assert!(titles.contains(&"Approve quote Q-0001, SYNTHETIC Tap"));
        assert!(titles.contains(&"Follow up: quote Q-0002, SYNTHETIC Tap"));
        assert!(titles.contains(&"Confirm INV-0001-PO1 with SYNTHETIC Vendor"));
        let late_invoice = brief.items.iter().find(|item| item.title.starts_with("Invoice INV-0001")).unwrap();
        assert_eq!((late_invoice.tone, late_invoice.detail.as_str()), ("warn", "$100.00 due, overdue 14 days."));
        assert!(!titles.iter().any(|title| title.contains("INV-0002")), "a paid invoice is not listed");
        assert_eq!(brief.items[0].tone, "warn", "act-today lines come first");
        let staff = build(&conn, &hub, false, &production::today(NOW), NOW).unwrap();
        let local = build(&conn, &hub, true, "2025-12-14", NOW).unwrap();
        assert_eq!(local.date, "2025-12-14", "the screen's own day wins");
        assert!(staff.items.iter().any(|item| item.title == "Quote Q-0001 is with the owner, SYNTHETIC Tap"));
    }
}
