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
/// Jobs due in hands within this many days show in Production.
const IN_HANDS_SOON: i64 = 3;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// warn: act today. hold: waiting on someone. ok: good news.
    pub tone: &'static str,
    pub title: String,
    pub detail: String,
    /// The page the line opens.
    pub go: &'static str,
    /// The Morning Brief section the line belongs to (approvals, followups, production, money, system).
    #[serde(skip)]
    pub section: &'static str,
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
                    go: "quotes", section: "approvals" });
            }
            "sent" => {
                open_quotes += quote.total;
                let days = quote.sent_at.map(|at| (now - at).max(0) / DAY).unwrap_or(0);
                items.push(Item {
                    tone: "hold",
                    title: format!("Follow up: quote {}, {who}", quote.number),
                    detail: format!("Sent {} ago. No answer recorded yet.", plural(days, "day")),
                    go: "quotes", section: "followups" });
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
        items.push(Item { tone, title: format!("Invoice {}, {who}", invoice.number), detail, go: "invoices", section: "money" });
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
                    items.push(Item { tone: "hold", title: format!("{number} waits for approval"), detail: format!("To {vendor}. The owner approves it before it is sent."), go: "ext.orders.board", section: "approvals" });
                }
            }
            "draft" => items.push(Item { tone: "hold", title: format!("Send {number} to {vendor}"), detail: "Still a draft. Nothing has gone to the vendor.".to_owned(), go: "ext.orders.board", section: "followups" }),
            "sent" => items.push(Item { tone: "hold", title: format!("Confirm {number} with {vendor}"), detail: format!("Sent {} ago, not confirmed yet.", plural(days, "day")), go: "ext.orders.board", section: "followups" }),
            _ => {}
        }
    }

    let mut late_jobs = 0;
    for card in production::board(conn, hub, false, &today, now)? {
        if card.late {
            late_jobs += 1;
            items.push(Item { tone: "warn", title: format!("Late: {}, {}", card.number, card.customer), detail: format!("In-hands date {} has passed. Step: {}.", card.in_hands, card.stage), go: "ext.production.board", section: "production" });
        }
        if !card.late && !card.closed && !card.delivered {
            if let Some(days) = day_number(&card.in_hands).map(|due| due - today_number).filter(|days| (0..=IN_HANDS_SOON).contains(days)) {
                let when = match days { 0 => "today".to_owned(), 1 => "tomorrow".to_owned(), _ => format!("in {days} days, {}", card.in_hands) };
                items.push(Item { tone: if days == 0 { "warn" } else { "hold" }, title: format!("In hands {when}: {}, {}", card.number, card.customer), detail: format!("Step: {}.", card.stage), go: "ext.production.board", section: "production" });
            }
        }
        if card.issues > 0 {
            items.push(Item { tone: "warn", title: format!("Receiving problem: {}, {}", card.number, card.customer), detail: format!("{} with short or damaged goods.", plural(card.issues as i64, "purchase order")), go: "ext.production.board", section: "production" });
        }
    }

    // Purchase orders waiting for her approval, and service contracts to bill this month.
    if approver {
        for po in crate::orders::rows(conn, None)?.into_iter().filter(|po| po.status == "draft" && po.approved_by.is_empty()) {
            items.push(Item { tone: "hold", title: format!("Approve {} to {}", po.number, po.vendor), detail: format!("{} at cost. It goes to the vendor once you approve it.", money(po.cost)), go: "ext.orders.board", section: "approvals" });
        }
        for contract in crate::rules::to_bill(conn, &today)? {
            items.push(Item { tone: "hold", title: format!("Bill {}: {}", contract.customer, contract.service), detail: format!("{} for {}. Day {} of the month.", money(contract.monthly), &today[..7], contract.bill_day), go: "ext.spend.rules", section: "money" });
        }
    }
    // Payments the business owes, due this week or overdue. The owner's own list.
    if approver {
        for (payable, overdue) in crate::spend::due_soon(conn, &today, 7)? {
            let detail = format!("{} due {}{}.", money(payable.amount), payable.due_on, if payable.what.is_empty() { String::new() } else { format!(", {}", payable.what) });
            items.push(Item { tone: if overdue { "warn" } else { "hold" }, title: format!("{}Pay {}", if overdue { "Overdue: " } else { "" }, payable.payee), detail, go: "ext.spend.board", section: "money" });
        }
    }

    // Her connected apps: payments to place, mail not on a job, new files, and any that failed.
    if approver {
        let waiting = crate::payments::waiting_count(conn)?;
        if waiting > 0 {
            items.push(Item { tone: "hold", title: format!("{} to put on invoices", plural(waiting, "card payment")), detail: "From Stripe or Square, with no invoice number in the description.".to_owned(), go: "ext.connect.payments", section: "money" });
        }
        let unfiled: i64 = conn.query_row("SELECT COUNT(*) FROM ext_fab_mail WHERE invoice_id IS NULL AND direction = 'in' AND sent_at > ?1", rusqlite::params![now - 7 * DAY], |r| r.get(0)).map_err(|e| e.to_string())?;
        if unfiled > 0 {
            items.push(Item { tone: "hold", title: format!("{} this week not on a job", plural(unfiled, "email")), detail: "File each on its job, or leave it.".to_owned(), go: "ext.connect.mail", section: "mail" });
        }
        let files = crate::folders::new_count(conn)?;
        if files > 0 {
            items.push(Item { tone: "hold", title: format!("{} in your Drive folders", plural(files, "new file")), detail: "Import the spreadsheets or skip them.".to_owned(), go: "ext.connect.board", section: "system" });
        }
        for c in crate::connect::list(conn)?.into_iter().filter(|c| c.last_run.is_some() && !c.last_ok) {
            items.push(Item { tone: "warn", title: format!("{} is not connected", c.label), detail: c.last_result.clone(), go: "ext.connect.board", section: "system" });
        }
    }

    items.extend(shipping(conn, hub, now)?);
    items.sort_by_key(|item| match item.tone { "warn" => 0, "hold" => 1, _ => 2 });
    Ok(Brief { date: today, open_quotes: round(open_quotes), pos_in_motion, receivables: round(receivables), late_jobs, items })
}

/// UPS packages from the tracking the app last read: problems, still moving, and delivered in the last day.
fn shipping(conn: &Connection, hub: &dyn HubReads, now: i64) -> Result<Vec<Item>, String> {
    let mut statement = conn
        .prepare(
            "SELECT t.tracking, t.status, t.delivered, t.checked_at, MIN(d.invoice_id) FROM ext_fab_tracking t
             JOIN ext_fab_delivery d ON UPPER(TRIM(d.tracking)) = t.tracking GROUP BY t.tracking ORDER BY t.tracking",
        )
        .map_err(|error| error.to_string())?;
    let rows: Vec<(String, String, i64, i64, i64)> = statement
        .query_map(params![], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())?;
    let mut items = Vec::new();
    for (tracking, status, delivered, checked_at, invoice_id) in rows {
        let job = hub.invoice(invoice_id).map(|invoice| format!("{}, {}", invoice.number, customer(hub, Some(invoice.contact_id)))).unwrap_or_else(|_| "a delivery".to_owned());
        let said = if status.trim().is_empty() { "No status yet".to_owned() } else { status.trim().to_owned() };
        let lower = said.to_lowercase();
        if delivered == 1 {
            if now - checked_at <= DAY {
                items.push(Item { tone: "ok", title: format!("Delivered: {job}"), detail: format!("UPS {tracking}. {said}."), go: "ext.production.shipping", section: "production" });
            }
        } else if lower.contains("exception") || lower.contains("delay") || lower.contains("return") {
            items.push(Item { tone: "warn", title: format!("Shipping problem: {job}"), detail: format!("UPS {tracking}. {said}."), go: "ext.production.shipping", section: "production" });
        } else {
            items.push(Item { tone: "hold", title: format!("On the way: {job}"), detail: format!("UPS {tracking}. {said}."), go: "ext.production.shipping", section: "production" });
        }
    }
    Ok(items)
}

/// Mail read from her own inboxes in the last day, newest first. Sender and subject only, never the body.
/// Code sorts it: mail on a job needs her, mail from a vendor on file is a vendor, the rest is for information.
fn mail(conn: &Connection, now: i64) -> Result<Vec<BriefLine>, String> {
    let mut statement = conn
        .prepare(
            "SELECT m.from_name, m.from_addr, m.subject, m.sent_at, m.invoice_id,
                    EXISTS (SELECT 1 FROM ext_fab_vendor v WHERE v.email <> '' AND LOWER(TRIM(v.email)) = LOWER(TRIM(m.from_addr)))
             FROM ext_fab_mail m WHERE m.direction = 'in' AND m.sent_at > ?1 ORDER BY m.sent_at DESC LIMIT ?2",
        )
        .map_err(|error| error.to_string())?;
    let rows: Vec<(String, String, String, i64, Option<i64>, bool)> = statement
        .query_map(params![now - DAY, MAIL_LINES as i64], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))
        .map_err(|error| error.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())?;
    let mut lines: Vec<BriefLine> = rows
        .into_iter()
        .map(|(name, addr, subject, _sent_at, invoice_id, vendor)| {
            let who = if name.trim().is_empty() { addr.trim().to_owned() } else { name.trim().to_owned() };
            let subject = if subject.trim().is_empty() { "(no subject)".to_owned() } else { subject.trim().to_owned() };
            let (tag, needs_you, detail) = match (invoice_id, vendor) {
                (Some(_), _) => ("Needs action", true, "On a job. Open it from the job's mail.".to_owned()),
                (None, true) => ("Vendor", false, "From a vendor on file.".to_owned()),
                (None, false) => ("For information", false, "Not on a job. File it on one if it belongs.".to_owned()),
            };
            BriefLine { text: format!("{who}: {subject}"), detail, page: "ext.connect.mail", tag: tag.to_owned(), needs_you }
        })
        .collect();
    lines.sort_by_key(|line| !line.needs_you);
    Ok(lines)
}

/// One line as the Hub's Morning Brief shows it (extension contract 5l).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BriefLine {
    pub text: String,
    pub detail: String,
    pub page: &'static str,
    pub tag: String,
    pub needs_you: bool,
}

const MAIL_LINES: usize = 15;

fn line(item: &Item) -> BriefLine {
    // An approval needs only the person who approves. Staff see it waits on the owner.
    let needs_you = if item.section == "approvals" { item.title.starts_with("Approve") } else { item.tone == "warn" };
    let tag = match item.tone { _ if item.section == "approvals" && !needs_you => "Waiting", "warn" => "Act today", "hold" => "Waiting", _ => "Good news" };
    BriefLine { text: item.title.clone(), detail: item.detail.clone(), page: item.go, tag: tag.to_owned(), needs_you }
}

/// The Morning Brief sections this app fills. The owner's own sections stay empty for staff.
fn section(ctx: &Ctx, input: &Value, id: &str) -> Result<Value, String> {
    let approver_role = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    let approver = ctx.user.as_ref().map_or(true, |user| user.role == approver_role);
    let backup = if approver && id == "system" {
        let (last, good) = ctx.last_backup()?;
        crate::checks::backup_warning(last.as_ref(), good, ctx.now).map(|(title, detail)| Item { tone: "warn", title, detail, go: "ext.connect.backups", section: "system" })
    } else {
        None
    };
    section_lines(ctx.conn, ctx, approver, id, &production::local_today(input, ctx.now), ctx.now, backup)
}

pub fn section_lines(conn: &Connection, hub: &dyn HubReads, approver: bool, id: &str, today: &str, now: i64, backup: Option<Item>) -> Result<Value, String> {
    if !approver && OWNER_SECTIONS.contains(&id) {
        return Ok(serde_json::json!({ "items": [], "note": "This section is for the owner." }));
    }
    let mut brief = build(conn, hub, approver, today, now)?;
    if let Some(item) = backup {
        brief.items.insert(0, item);
    }
    let mut lines: Vec<BriefLine> = if id == "mail" { mail(conn, now)? } else { Vec::new() };
    lines.extend(brief.items.iter().filter(|item| item.section == id).map(line));
    let note = match (id, lines.is_empty()) {
        ("approvals", true) => "Nothing waits for approval.".to_owned(),
        ("followups", true) => "No quotes or orders to chase.".to_owned(),
        ("production", true) => "No late jobs, nothing due in hands in the next three days, no packages moving.".to_owned(),
        ("money", true) => "No balances, bills or payments to place.".to_owned(),
        ("money", false) => format!("{} open on invoices. {} on open quotes.", money(brief.receivables), money(brief.open_quotes)),
        ("mail", true) => "No mail in the last day. Mail shows here once Email is connected under Connections.".to_owned(),
        ("system", true) => "Backups are current and every connection worked on its last run.".to_owned(),
        _ => String::new(),
    };
    Ok(serde_json::json!({ "items": lines, "note": note }))
}

const OWNER_SECTIONS: [&str; 3] = ["money", "mail", "system"];

pub fn run_approvals(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    section(ctx, input, "approvals")
}
pub fn run_followups(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    section(ctx, input, "followups")
}
pub fn run_production(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    section(ctx, input, "production")
}
pub fn run_money(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    section(ctx, input, "money")
}
pub fn run_mail(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    section(ctx, input, "mail")
}
pub fn run_system(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    section(ctx, input, "system")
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
            brief.items.insert(0, Item { tone: "warn", title, detail, go: "ext.connect.board", section: "system" });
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

    fn texts(value: &Value) -> Vec<String> {
        value["items"].as_array().unwrap().iter().map(|item| item["text"].as_str().unwrap().to_owned()).collect()
    }

    #[test]
    fn each_brief_section_holds_its_own_lines_and_staff_do_not_see_the_owners() {
        let conn = test_db();
        let mut overdue = invoice(1, "INV-0001", vec![line("SYNTHETIC polo", 10.0, 5.0, 10.0)]);
        overdue.due_date = "2025-12-01".to_owned();
        let hub = FakeHub {
            invoices: vec![overdue],
            quotes: vec![quote(1, "Q-0001", "waiting", 3920.0, None), quote(2, "Q-0002", "sent", 865.0, Some(NOW - 3 * DAY))],
            ..Default::default()
        };
        let today = production::today(NOW);
        let approvals = section_lines(&conn, &hub, true, "approvals", &today, NOW, None).unwrap();
        assert_eq!(texts(&approvals), vec!["Approve quote Q-0001, SYNTHETIC Tap"]);
        assert_eq!(approvals["items"][0]["needsYou"], true);
        assert_eq!(approvals["items"][0]["page"], "quotes");
        let followups = section_lines(&conn, &hub, true, "followups", &today, NOW, None).unwrap();
        assert_eq!(texts(&followups), vec!["Follow up: quote Q-0002, SYNTHETIC Tap"]);
        assert_eq!(followups["items"][0]["tag"], "Waiting");
        let money_view = section_lines(&conn, &hub, true, "money", &today, NOW, None).unwrap();
        assert_eq!(texts(&money_view), vec!["Invoice INV-0001, SYNTHETIC Tap"]);
        assert_eq!(money_view["note"], "$100.00 open on invoices. $4,785.00 on open quotes.");
        for owner_only in ["money", "mail", "system"] {
            let staff = section_lines(&conn, &hub, false, owner_only, &today, NOW, None).unwrap();
            assert!(texts(&staff).is_empty(), "{owner_only} is the owner's");
            assert_eq!(staff["note"], "This section is for the owner.");
        }
        let staff_approvals = section_lines(&conn, &hub, false, "approvals", &today, NOW, None).unwrap();
        assert_eq!(texts(&staff_approvals), vec!["Quote Q-0001 is with the owner, SYNTHETIC Tap"]);
        assert_eq!(staff_approvals["items"][0]["needsYou"], false);
        let backup = Item { tone: "warn", title: "SYNTHETIC backup warning".to_owned(), detail: String::new(), go: "ext.connect.backups", section: "system" };
        let system = section_lines(&conn, &hub, true, "system", &today, NOW, Some(backup)).unwrap();
        assert_eq!(texts(&system), vec!["SYNTHETIC backup warning"]);
        let empty = section_lines(&conn, &FakeHub::default(), true, "production", &today, NOW, None).unwrap();
        assert!(texts(&empty).is_empty());
        assert!(empty["note"].as_str().unwrap().starts_with("No late jobs"));
    }

    #[test]
    fn mail_shows_sender_and_subject_from_the_last_day_sorted_by_code() {
        let conn = test_db();
        conn.execute("INSERT INTO ext_fab_vendor (name, email, updated_at) VALUES ('SYNTHETIC Mill', 'orders@synthetic-mill.example', 1)", params![]).unwrap();
        let add = |from: &str, subject: &str, at: i64, invoice: Option<i64>| {
            conn.execute(
                "INSERT INTO ext_fab_mail (connection_id, direction, uid, from_name, from_addr, subject, sent_at, body, invoice_id, created_at) VALUES (1, 'in', ?3, '', ?1, ?2, ?3, 'SYNTHETIC body never shown', ?4, ?3)",
                params![from, subject, at, invoice],
            )
            .unwrap();
        };
        add("news@synthetic.example", "SYNTHETIC weekly", NOW - 3_600, None);
        add("orders@synthetic-mill.example", "SYNTHETIC ship notice", NOW - 7_200, None);
        add("buyer@synthetic-tap.example", "SYNTHETIC proof ok", NOW - 10_800, Some(1));
        add("old@synthetic.example", "SYNTHETIC last week", NOW - 3 * DAY, None);
        let view = section_lines(&conn, &FakeHub::default(), true, "mail", &production::today(NOW), NOW, None).unwrap();
        let items = view["items"].as_array().unwrap();
        let tags: Vec<&str> = items.iter().map(|item| item["tag"].as_str().unwrap()).collect();
        assert_eq!(&tags[..3], &["Needs action", "For information", "Vendor"]);
        assert_eq!(items[0]["text"], "buyer@synthetic-tap.example: SYNTHETIC proof ok");
        assert!(!items.iter().any(|item| item["text"].as_str().unwrap().contains("last week")), "only the last day");
        assert!(!view.to_string().contains("body never shown"), "the body never leaves the mail table");
    }

    #[test]
    fn production_lists_jobs_due_in_hands_soon_and_ups_packages() {
        let conn = test_db();
        let hub = FakeHub { invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC polo", 10.0, 5.0, 10.0)]), invoice(2, "INV-0002", vec![line("SYNTHETIC cap", 1.0, 1.0, 2.0)]), invoice(3, "INV-0003", vec![line("SYNTHETIC mug", 1.0, 1.0, 2.0)])], ..Default::default() };
        let today = production::today(NOW);
        production::board(&conn, &hub, false, &today, NOW).unwrap();
        production::set_in_hands(&conn, &hub, 1, &add_days(&today, 1), "SYNTHETIC", NOW).unwrap();
        production::set_in_hands(&conn, &hub, 2, &add_days(&today, 9), "SYNTHETIC", NOW).unwrap();
        for (number, invoice_id, tracking) in [("D2", 2, "1ZSYNTHETIC2"), ("D3", 3, "1ZSYNTHETIC3")] {
            conn.execute("INSERT INTO ext_fab_delivery (number, invoice_id, delivered_on, how, tracking, recorded_at) VALUES (?1, ?2, ?3, 'shipped', ?4, ?5)", params![number, invoice_id, today, tracking, NOW]).unwrap();
        }
        conn.execute("INSERT INTO ext_fab_tracking (tracking, status, delivered, checked_at) VALUES ('1ZSYNTHETIC2', 'Exception: address', 0, ?1), ('1ZSYNTHETIC3', 'Delivered', 1, ?1)", params![NOW]).unwrap();
        let view = section_lines(&conn, &hub, false, "production", &today, NOW, None).unwrap();
        let shown = texts(&view);
        assert_eq!(shown[0], "Shipping problem: INV-0002, SYNTHETIC Tap");
        assert!(shown.contains(&"In hands tomorrow: INV-0001, SYNTHETIC Tap".to_owned()));
        assert!(shown.contains(&"Delivered: INV-0003, SYNTHETIC Tap".to_owned()));
        assert!(!shown.iter().any(|text| text.starts_with("In hands") && text.contains("INV-0002")), "nine days out, and shipped, is not soon");
    }
}
