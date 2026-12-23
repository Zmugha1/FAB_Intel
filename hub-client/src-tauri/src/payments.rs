//! Card payments from her Stripe accounts and Square, read with read-only keys. A payment that names
//! an invoice or quote number, for no more than the balance, is recorded on that invoice by itself;
//! the invoice turns paid and the delivery hold lifts. Anything else waits on the Card payments page
//! with a suggested invoice for her one click. No card number, last four or card brand is ever read
//! into FAB Intel: only the amount, the date, the description and who paid.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

use crate::cmd::{arg, Ctx};
use crate::connect::{require_owner, Conn};
use crate::hub::{HubPay, HubReads};
use crate::money::{cents, dollars};
use crate::net::{encode, get, Net};

const FIRST_SYNC_DAYS: i64 = 60;
const MAX_PAGES: usize = 10;

/// One payment as the service reports it, before matching.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    pub source_id: String,
    pub amount_cents: i64,
    pub currency: String,
    pub paid_on: String,
    pub description: String,
    pub payer_name: String,
    pub payer_email: String,
    /// Every free text the payment carries, searched for an invoice number.
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub id: i64,
    pub source: String,
    pub source_id: String,
    pub amount: f64,
    pub paid_on: String,
    pub description: String,
    pub payer_name: String,
    pub payer_email: String,
    pub status: String,
    pub invoice_id: Option<i64>,
    pub invoice: String,
    pub note: String,
    pub connection: String,
}

fn bearer(key: &str) -> Vec<(String, String)> {
    vec![("Authorization".to_owned(), format!("Bearer {key}")), ("Accept".to_owned(), "application/json".to_owned())]
}

fn failure(service: &str, status: u16, body: &str) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().or(v["errors"][0]["detail"].as_str()).map(str::to_owned))
        .unwrap_or_default();
    match status {
        401 => format!("{service} did not accept the key. Paste it again. {message}"),
        403 => format!("The {service} key cannot read payments. Give it read access to payments. {message}"),
        _ => format!("{service} answered {status}. {message}"),
    }
}

fn stripe_page(net: &dyn Net, key: &str, since: i64, after: Option<&str>) -> Result<Value, String> {
    let mut url = format!("https://api.stripe.com/v1/charges?limit=100&{}={since}", encode("created[gte]"));
    if let Some(after) = after {
        url.push_str(&format!("&starting_after={}", encode(after)));
    }
    let response = net.send(&get(url, bearer(key)))?;
    if response.status != 200 {
        return Err(failure("Stripe", response.status, &response.body));
    }
    serde_json::from_str(&response.body).map_err(|_| "Stripe sent something that is not a list of payments.".to_owned())
}

pub fn stripe_test(net: &dyn Net, key: &str) -> Result<String, String> {
    let page = stripe_page(net, key, 0, None)?;
    Ok(format!("Stripe accepted the key. It can read payments ({} found on the first page).", page["data"].as_array().map_or(0, Vec::len)))
}

/// Succeeded, not refunded, in dollars. Everything else is left out.
pub fn stripe_seen(page: &Value) -> Vec<Seen> {
    let mut out = Vec::new();
    for charge in page["data"].as_array().into_iter().flatten() {
        if charge["status"] != "succeeded" || charge["paid"] != true || charge["refunded"] == true || charge["currency"] != "usd" {
            continue;
        }
        let amount = charge["amount"].as_i64().unwrap_or(0) - charge["amount_refunded"].as_i64().unwrap_or(0);
        if amount <= 0 {
            continue;
        }
        let description = charge["description"].as_str().unwrap_or_default().to_owned();
        let metadata: Vec<String> = charge["metadata"].as_object().map(|m| m.values().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        out.push(Seen {
            source_id: charge["id"].as_str().unwrap_or_default().to_owned(),
            amount_cents: amount,
            currency: "usd".to_owned(),
            paid_on: crate::net::day_of(charge["created"].as_i64().unwrap_or(0)),
            text: [description.clone(), metadata.join(" "), charge["statement_descriptor"].as_str().unwrap_or_default().to_owned()].join(" "),
            description,
            payer_name: charge["billing_details"]["name"].as_str().unwrap_or_default().to_owned(),
            payer_email: charge["billing_details"]["email"].as_str().or(charge["receipt_email"].as_str()).unwrap_or_default().to_lowercase(),
        });
    }
    out
}

fn square_page(net: &dyn Net, token: &str, begin: &str, cursor: Option<&str>) -> Result<Value, String> {
    let mut url = format!("https://connect.squareup.com/v2/payments?limit=100&sort_order=ASC&begin_time={}", encode(begin));
    if let Some(cursor) = cursor {
        url.push_str(&format!("&cursor={}", encode(cursor)));
    }
    let response = net.send(&get(url, bearer(token)))?;
    if response.status != 200 {
        return Err(failure("Square", response.status, &response.body));
    }
    serde_json::from_str(&response.body).map_err(|_| "Square sent something that is not a list of payments.".to_owned())
}

pub fn square_test(net: &dyn Net, token: &str) -> Result<String, String> {
    let page = square_page(net, token, "2020-01-01T00:00:00Z", None)?;
    Ok(format!("Square accepted the token. It can read payments ({} found on the first page).", page["payments"].as_array().map_or(0, Vec::len)))
}

pub fn square_seen(page: &Value) -> Vec<Seen> {
    let mut out = Vec::new();
    for payment in page["payments"].as_array().into_iter().flatten() {
        if payment["status"] != "COMPLETED" || payment["amount_money"]["currency"] != "USD" {
            continue;
        }
        let amount = payment["amount_money"]["amount"].as_i64().unwrap_or(0) - payment["refunded_money"]["amount"].as_i64().unwrap_or(0);
        if amount <= 0 {
            continue;
        }
        let note = payment["note"].as_str().unwrap_or_default().to_owned();
        let reference = payment["reference_id"].as_str().unwrap_or_default().to_owned();
        out.push(Seen {
            source_id: payment["id"].as_str().unwrap_or_default().to_owned(),
            amount_cents: amount,
            currency: "usd".to_owned(),
            paid_on: payment["created_at"].as_str().unwrap_or_default().chars().take(10).collect(),
            text: format!("{note} {reference}"),
            description: if note.is_empty() { reference } else { note },
            payer_name: String::new(),
            payer_email: payment["buyer_email_address"].as_str().unwrap_or_default().to_lowercase(),
        });
    }
    out
}

/// Invoice and quote numbers, longest first, each with its invoice.
fn numbers(hub: &dyn HubReads) -> Result<Vec<(String, i64)>, String> {
    let mut out = Vec::new();
    for id in hub.invoice_ids()? {
        let invoice = hub.invoice(id)?;
        out.push((invoice.number.to_uppercase(), id));
        if let Some(quote) = invoice.quote_number {
            out.push((quote.to_uppercase(), id));
        }
    }
    out.retain(|(n, _)| n.len() >= 4);
    out.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    Ok(out)
}

/// The invoice to suggest when no number is named: the one open invoice whose balance is exactly
/// the amount and whose customer is the payer, or else the one open invoice at exactly the amount.
fn suggest(hub: &dyn HubReads, seen: &Seen) -> Result<Option<i64>, String> {
    let mut same_amount = Vec::new();
    for id in hub.invoice_ids()? {
        let invoice = hub.invoice(id)?;
        if invoice.status == "void" || invoice.balance <= 0.0 || cents(invoice.balance) != seen.amount_cents {
            continue;
        }
        let email = hub.contact(invoice.contact_id).map(|c| c.email.to_lowercase()).unwrap_or_default();
        same_amount.push((id, !seen.payer_email.is_empty() && email.trim() == seen.payer_email));
    }
    let by_payer: Vec<i64> = same_amount.iter().filter(|(_, payer)| *payer).map(|(id, _)| *id).collect();
    Ok(match (by_payer.as_slice(), same_amount.as_slice()) {
        ([only], _) => Some(*only),
        ([], [(only, _)]) => Some(*only),
        _ => None,
    })
}

fn label(source: &str) -> &'static str {
    if source == "square" { "Square" } else { "Stripe" }
}

/// Files each payment once. Returns (new, recorded on invoices by themselves).
pub fn file(conn: &Connection, hub: &dyn HubPay, connection_id: i64, source: &str, payments: &[Seen], now: i64) -> Result<(usize, usize), String> {
    let numbers = numbers(hub)?;
    let (mut new, mut recorded) = (0, 0);
    for seen in payments {
        if seen.source_id.is_empty() {
            continue;
        }
        let known: Option<i64> = conn.query_row("SELECT id FROM ext_fab_payment_seen WHERE source = ?1 AND source_id = ?2", params![source, seen.source_id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        if known.is_some() {
            continue;
        }
        new += 1;
        let named = numbers.iter().find(|(number, _)| crate::mail::names(&seen.text, number)).map(|(number, id)| (number.clone(), *id));
        let note = format!("{} {}", label(source), seen.source_id);
        let (status, invoice_id, why) = match &named {
            Some((number, id)) => match hub.invoice(*id) {
                Ok(invoice) if invoice.status != "void" && seen.amount_cents <= cents(invoice.balance) => match hub.record_payment(*id, dollars(seen.amount_cents), "card", &seen.paid_on, &note) {
                    Ok(_) => {
                        recorded += 1;
                        ("recorded", Some(*id), format!("{number} in the payment, recorded by itself"))
                    }
                    Err(error) => ("new", Some(*id), format!("{number} in the payment, not recorded: {error}")),
                },
                Ok(invoice) => ("new", Some(*id), format!("{number} in the payment, but it is more than the balance of ${:.2}", invoice.balance)),
                Err(_) => ("new", None, String::new()),
            },
            None => match suggest(hub, seen)? {
                Some(id) => ("new", Some(id), "same amount as the balance".to_owned()),
                None => ("new", None, String::new()),
            },
        };
        conn.execute(
            "INSERT INTO ext_fab_payment_seen (connection_id, source, source_id, amount_cents, currency, paid_on, description, payer_name, payer_email, status, invoice_id, note, decided_by, decided_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                connection_id,
                source,
                seen.source_id,
                seen.amount_cents,
                seen.currency,
                seen.paid_on,
                seen.description,
                seen.payer_name,
                seen.payer_email,
                status,
                invoice_id,
                why,
                if status == "recorded" { "FAB Intel" } else { "" },
                if status == "recorded" { Some(now) } else { None },
                now
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok((new, recorded))
}

fn since(c: &Conn, now: i64) -> i64 {
    c.last_run.filter(|_| c.last_ok).map(|run| run - 3 * 86_400).unwrap_or(now - FIRST_SYNC_DAYS * 86_400)
}

fn summary((new, recorded): (usize, usize)) -> String {
    format!("{new} new payments, {recorded} recorded on invoices by themselves.")
}

pub fn sync_stripe(conn: &Connection, hub: &dyn HubPay, net: &dyn Net, c: &Conn, key: &str, now: i64) -> Result<String, String> {
    let from = since(c, now);
    let mut all = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let page = stripe_page(net, key, from, after.as_deref())?;
        all.extend(stripe_seen(&page));
        let last = page["data"].as_array().and_then(|list| list.last()).and_then(|c| c["id"].as_str()).map(str::to_owned);
        if page["has_more"] != true || last.is_none() {
            break;
        }
        after = last;
    }
    Ok(summary(file(conn, hub, c.id, "stripe", &all, now)?))
}

pub fn sync_square(conn: &Connection, hub: &dyn HubPay, net: &dyn Net, c: &Conn, token: &str, now: i64) -> Result<String, String> {
    let begin = format!("{}T00:00:00Z", crate::net::day_of(since(c, now)));
    let mut all = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let page = square_page(net, token, &begin, cursor.as_deref())?;
        all.extend(square_seen(&page));
        cursor = page["cursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }
    Ok(summary(file(conn, hub, c.id, "square", &all, now)?))
}

pub fn waiting_count(conn: &Connection) -> Result<i64, String> {
    conn.query_row("SELECT COUNT(*) FROM ext_fab_payment_seen WHERE status = 'new'", [], |r| r.get(0)).map_err(|e| e.to_string())
}

pub fn list(conn: &Connection, hub: &dyn HubReads, status: &str) -> Result<Vec<Payment>, String> {
    let mut statement = conn
        .prepare(
            "SELECT p.id, p.source, p.source_id, p.amount_cents, p.paid_on, p.description, p.payer_name, p.payer_email, p.status, p.invoice_id, p.note, COALESCE(c.label, '')
             FROM ext_fab_payment_seen p LEFT JOIN ext_fab_connection c ON c.id = p.connection_id WHERE p.status = ?1 ORDER BY p.paid_on DESC, p.id DESC LIMIT 200",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map(params![status], |r| {
            Ok(Payment {
                id: r.get(0)?,
                source: r.get(1)?,
                source_id: r.get(2)?,
                amount: dollars(r.get(3)?),
                paid_on: r.get(4)?,
                description: r.get(5)?,
                payer_name: r.get(6)?,
                payer_email: r.get(7)?,
                status: r.get(8)?,
                invoice_id: r.get(9)?,
                invoice: String::new(),
                note: r.get(10)?,
                connection: r.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut list = rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    for payment in &mut list {
        if let Some(id) = payment.invoice_id {
            payment.invoice = hub.invoice(id).map(|i| format!("{} {} (balance ${:.2})", i.number, i.title, i.balance)).unwrap_or_default();
        }
    }
    Ok(list)
}

/// She records a waiting payment on the invoice she picks.
pub fn record(conn: &Connection, hub: &dyn HubPay, id: i64, invoice_id: i64, who: &str, now: i64) -> Result<(), String> {
    let (source, source_id, amount, paid_on, status): (String, String, i64, String, String) = conn
        .query_row("SELECT source, source_id, amount_cents, paid_on, status FROM ext_fab_payment_seen WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or("That payment is not in the list.")?;
    if status != "new" {
        return Err("That payment is already recorded or set aside.".to_owned());
    }
    hub.record_payment(invoice_id, dollars(amount), "card", &paid_on, &format!("{} {source_id}", label(&source)))?;
    conn.execute(
        "UPDATE ext_fab_payment_seen SET status = 'recorded', invoice_id = ?2, note = 'recorded by ' || ?3, decided_by = ?3, decided_at = ?4 WHERE id = ?1",
        params![id, invoice_id, who, now],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// A payment that is not for an invoice (a deposit for something else, a personal sale).
pub fn set_aside(conn: &Connection, id: i64, who: &str, now: i64) -> Result<(), String> {
    let changed = conn
        .execute("UPDATE ext_fab_payment_seen SET status = 'ignored', note = 'set aside by ' || ?2, decided_by = ?2, decided_at = ?3 WHERE id = ?1 AND status = 'new'", params![id, who, now])
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("That payment is not waiting.".to_owned());
    }
    Ok(())
}

fn board(ctx: &Ctx) -> Result<Value, String> {
    let mut open = Vec::new();
    for id in ctx.invoice_ids()?.into_iter().rev() {
        let invoice = ctx.invoice(id)?;
        if invoice.status != "void" && invoice.balance > 0.0 {
            open.push(json!({ "id": id, "label": format!("{} {} (balance ${:.2})", invoice.number, invoice.title, invoice.balance) }));
        }
    }
    Ok(json!({
        "waiting": list(ctx.conn, ctx, "new")?,
        "recorded": list(ctx.conn, ctx, "recorded")?,
        "setAside": list(ctx.conn, ctx, "ignored")?,
        "openInvoices": open,
    }))
}

pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    board(ctx)
}

pub fn run_record(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let invoice_id: i64 = arg(input, "invoiceId")?;
    record(ctx.conn, ctx, id, invoice_id, &crate::connect::who(ctx), ctx.now)?;
    board(ctx)
}

pub fn run_set_aside(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    set_aside(ctx.conn, id, &crate::connect::who(ctx), ctx.now)?;
    ctx.audit("ext.connect.payment_set_aside", &format!("payment:{id}"), "set aside")?;
    board(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};
    use crate::money::test_db;
    use crate::net::fake::FakeNet;

    fn hub() -> FakeHub {
        FakeHub {
            invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC tee", 10.0, 5.0, 12.0)]), invoice(2, "INV-0002", vec![line("SYNTHETIC cap", 1.0, 20.0, 45.5)])],
            ..FakeHub::default()
        }
    }

    fn charges() -> String {
        json!({ "has_more": false, "data": [
            { "id": "ch_1", "amount": 12000, "amount_refunded": 0, "currency": "usd", "created": 1_798_588_800, "status": "succeeded", "paid": true, "refunded": false,
              "description": "Invoice INV-0001", "metadata": {}, "billing_details": { "name": "SYNTHETIC Buyer", "email": "buyer@example.com" },
              "payment_method_details": { "card": { "last4": "4242", "brand": "visa" } } },
            { "id": "ch_2", "amount": 4550, "amount_refunded": 0, "currency": "usd", "created": 1_798_588_800, "status": "succeeded", "paid": true, "refunded": false,
              "description": "Payment", "metadata": {}, "billing_details": { "name": "", "email": null }, "receipt_email": "other@example.com" },
            { "id": "ch_3", "amount": 999, "amount_refunded": 999, "currency": "usd", "created": 1_798_588_800, "status": "succeeded", "paid": true, "refunded": true, "description": "INV-0002" },
            { "id": "ch_4", "amount": 500, "currency": "usd", "created": 1_798_588_800, "status": "failed", "paid": false, "description": "INV-0002" }
        ]})
        .to_string()
    }

    #[test]
    fn a_named_invoice_is_recorded_by_itself_and_the_rest_waits_with_a_suggestion() {
        let conn = test_db();
        let hub = hub();
        let id = crate::connect::save(&conn, None, "stripe", "FAB Stripe", &Default::default(), "o", 1).unwrap();
        let c = crate::connect::get(&conn, id).unwrap();
        let net = FakeNet::new(vec![("api.stripe.com/v1/charges", 200, charges())]);
        let text = sync_stripe(&conn, &hub, &net, &c, "rk_test_x", 1_798_600_000).unwrap();
        assert_eq!(text, "2 new payments, 1 recorded on invoices by themselves.");
        let calls = net.calls.borrow();
        assert!(calls[0].0.contains("created%5Bgte%5D=") && calls[0].1.iter().any(|(k, v)| k == "Authorization" && v == "Bearer rk_test_x"));
        assert_eq!(hub.payments.borrow()[0], (1, 120.0, "Stripe ch_1".to_owned()));
        let waiting = list(&conn, &hub, "new").unwrap();
        assert_eq!((waiting.len(), waiting[0].invoice_id, waiting[0].note.as_str()), (1, Some(2), "same amount as the balance"));
        // Nothing about the card is kept anywhere.
        let kept: String = conn.query_row("SELECT group_concat(description || payer_name || payer_email || note, '|') FROM ext_fab_payment_seen", [], |r| r.get(0)).unwrap();
        assert!(!kept.contains("4242") && !kept.to_lowercase().contains("visa"));
        // A second sync files nothing twice.
        drop(calls);
        assert_eq!(sync_stripe(&conn, &hub, &net, &c, "rk_test_x", 1_798_600_100).unwrap(), "0 new payments, 0 recorded on invoices by themselves.");
        record(&conn, &hub, waiting[0].id, 2, "SYNTHETIC Owner", 5).unwrap();
        assert!(record(&conn, &hub, waiting[0].id, 2, "SYNTHETIC Owner", 6).unwrap_err().contains("already"));
        assert_eq!(hub.payments.borrow().len(), 2);
        assert_eq!(waiting_count(&conn).unwrap(), 0);
    }

    #[test]
    fn a_payment_over_the_balance_waits_and_a_bad_key_says_so() {
        let conn = test_db();
        let hub = hub();
        let seen = Seen { source_id: "ch_9".to_owned(), amount_cents: 99_999, paid_on: "2026-12-22".to_owned(), text: "INV-0001".to_owned(), ..Default::default() };
        assert_eq!(file(&conn, &hub, 1, "stripe", &[seen], 1).unwrap(), (1, 0));
        assert!(list(&conn, &hub, "new").unwrap()[0].note.contains("more than the balance"));
        set_aside(&conn, list(&conn, &hub, "new").unwrap()[0].id, "SYNTHETIC Owner", 2).unwrap();
        assert_eq!(list(&conn, &hub, "ignored").unwrap().len(), 1);
        let net = FakeNet::new(vec![("stripe", 401, json!({ "error": { "message": "Invalid API Key provided" } }).to_string())]);
        assert!(stripe_test(&net, "rk_bad").unwrap_err().contains("did not accept the key"));
    }

    #[test]
    fn square_payments_are_read_by_note_and_reference() {
        let page = json!({ "payments": [
            { "id": "sq1", "created_at": "2026-12-20T15:00:00Z", "amount_money": { "amount": 4550, "currency": "USD" }, "status": "COMPLETED", "note": "", "reference_id": "INV-0002", "buyer_email_address": "Buyer@Example.com" },
            { "id": "sq2", "created_at": "2026-12-20T15:00:00Z", "amount_money": { "amount": 100, "currency": "USD" }, "status": "CANCELED" }
        ], "cursor": null });
        let seen = square_seen(&page);
        assert_eq!(seen.len(), 1);
        assert_eq!((seen[0].paid_on.as_str(), seen[0].payer_email.as_str(), seen[0].description.as_str()), ("2026-12-20", "buyer@example.com", "INV-0002"));
        let conn = test_db();
        let hub = hub();
        let id = crate::connect::save(&conn, None, "square", "Square", &Default::default(), "o", 1).unwrap();
        let c = crate::connect::get(&conn, id).unwrap();
        let net = FakeNet::new(vec![("connect.squareup.com/v2/payments", 200, page.to_string())]);
        assert_eq!(sync_square(&conn, &hub, &net, &c, "EAAAtoken", 1_798_600_000).unwrap(), "1 new payments, 1 recorded on invoices by themselves.");
        assert!(net.calls.borrow()[0].0.contains("begin_time=2026-10-"));
        assert_eq!(hub.payments.borrow()[0].2, "Square sq1");
    }
}
