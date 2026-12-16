//! Expenses and payments owed. Business receipts (date, place, amount, who she met, which business,
//! paid personally and when she was paid back), each with its receipt photo read by the local model
//! on this computer, and one-time payments the business owes with due dates. Owner only. Due and
//! overdue payments show in her Morning Brief. Exports to Excel for her accountant.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::cmd::{arg, opt, Ctx};
use crate::money::{cents, dollars};

pub const PART: &str = "ext.spend";
pub const PAGE: &str = "ext.spend.board";
pub const MIGRATION: &str = include_str!("../migrations/011_expenses.sql");
pub const CATEGORIES: &[&str] = &["Meals and meetings", "Travel and mileage", "Supplies", "Software and domains", "Shipping and postage", "Events", "Moving and storage", "Other"];

const RECEIPT_INSTRUCTIONS: &str = "You read one photo of a store or restaurant receipt. Return one JSON object with these keys: \
spentOn (YYYY-MM-DD or empty), place (the store or restaurant name and town), amount (the total paid, a number), category \
(one of: Meals and meetings, Travel and mileage, Supplies, Software and domains, Shipping and postage, Events, Moving and storage, Other). \
Never copy a card number or any part of one. Use empty strings and 0 for anything you cannot read. Never invent a value.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Expense {
    pub id: Option<i64>,
    pub spent_on: String,
    pub place: String,
    pub amount: f64,
    pub category: String,
    pub business: String,
    pub met_with: String,
    pub purpose: String,
    pub paid_personally: bool,
    pub repaid_on: String,
    #[serde(skip_deserializing)]
    pub has_receipt: bool,
    #[serde(skip_deserializing)]
    pub recorded_by: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Payable {
    pub id: Option<i64>,
    pub payee: String,
    pub what: String,
    pub amount: f64,
    pub due_on: String,
    pub paid_on: String,
    pub note: String,
}

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

/// A long digit run, as a card number would be, anywhere in a field. Receipts print only the
/// last four digits; anything longer is refused so no card number is ever kept.
fn has_card_like_number(text: &str) -> bool {
    let mut run = 0;
    for c in text.chars() {
        if c.is_ascii_digit() {
            run += 1;
            if run >= 12 {
                return true;
            }
        } else if c != ' ' && c != '-' {
            run = 0;
        }
    }
    false
}

fn check_text(fields: &[&str]) -> Result<(), String> {
    if fields.iter().any(|field| has_card_like_number(field)) {
        return Err("A long number like a card number cannot be kept. Remove it and save again.".to_owned());
    }
    Ok(())
}

fn date_or_empty(date: &str, what: &str) -> Result<(), String> {
    if date.is_empty() || crate::production::is_date(date) {
        Ok(())
    } else {
        Err(format!("Give the {what} as YYYY-MM-DD."))
    }
}

pub fn save_expense(conn: &Connection, expense: &Expense, receipt: Option<(&str, &[u8])>, who: &str, now: i64) -> Result<i64, String> {
    if !crate::production::is_date(&expense.spent_on) {
        return Err("Give the date of the expense as YYYY-MM-DD.".to_owned());
    }
    date_or_empty(&expense.repaid_on, "date you were paid back")?;
    if expense.amount <= 0.0 {
        return Err("An expense is more than zero.".to_owned());
    }
    check_text(&[&expense.place, &expense.category, &expense.business, &expense.met_with, &expense.purpose])?;
    if let Some((mime, bytes)) = receipt {
        crate::importer::picture_mime(bytes)?;
        if !mime.starts_with("image/") {
            return Err("Add the receipt as a photo.".to_owned());
        }
    }
    let values = (expense.spent_on.as_str(), expense.place.trim(), cents(expense.amount), expense.category.trim(), expense.business.trim(), expense.met_with.trim(), expense.purpose.trim(), expense.paid_personally, expense.repaid_on.as_str());
    let id = match expense.id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE ext_fab_expense SET spent_on = ?2, place = ?3, amount_cents = ?4, category = ?5, business = ?6, met_with = ?7, purpose = ?8, paid_personally = ?9, repaid_on = ?10 WHERE id = ?1",
                    params![id, values.0, values.1, values.2, values.3, values.4, values.5, values.6, values.7, values.8],
                )
                .map_err(err)?;
            if changed == 0 {
                return Err("That expense is not on file.".to_owned());
            }
            id
        }
        None => {
            conn.execute(
                "INSERT INTO ext_fab_expense (spent_on, place, amount_cents, category, business, met_with, purpose, paid_personally, repaid_on, recorded_by, recorded_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![values.0, values.1, values.2, values.3, values.4, values.5, values.6, values.7, values.8, who, now],
            )
            .map_err(err)?;
            conn.last_insert_rowid()
        }
    };
    if let Some((mime, bytes)) = receipt {
        conn.execute("UPDATE ext_fab_expense SET receipt = ?2, receipt_mime = ?3 WHERE id = ?1", params![id, bytes, mime]).map_err(err)?;
    }
    Ok(id)
}

pub fn expenses(conn: &Connection, month: &str) -> Result<Vec<Expense>, String> {
    let mut statement = conn
        .prepare(
            "SELECT id, spent_on, place, amount_cents, category, business, met_with, purpose, paid_personally, repaid_on, receipt IS NOT NULL, recorded_by \
             FROM ext_fab_expense WHERE ?1 = '' OR substr(spent_on, 1, 7) = ?1 ORDER BY spent_on DESC, id DESC",
        )
        .map_err(err)?;
    let rows = statement
        .query_map(params![month], |row| {
            Ok(Expense {
                id: Some(row.get(0)?),
                spent_on: row.get(1)?,
                place: row.get(2)?,
                amount: dollars(row.get(3)?),
                category: row.get(4)?,
                business: row.get(5)?,
                met_with: row.get(6)?,
                purpose: row.get(7)?,
                paid_personally: row.get(8)?,
                repaid_on: row.get(9)?,
                has_receipt: row.get(10)?,
                recorded_by: row.get(11)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub fn receipt(conn: &Connection, id: i64) -> Result<(String, Vec<u8>), String> {
    conn.query_row("SELECT receipt_mime, receipt FROM ext_fab_expense WHERE id = ?1 AND receipt IS NOT NULL", params![id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()
        .map_err(err)?
        .ok_or_else(|| "No receipt photo is on file for that expense.".to_owned())
}

pub fn remove_expense(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM ext_fab_expense WHERE id = ?1", params![id]).map_err(err)?;
    Ok(())
}

pub fn save_payable(conn: &Connection, payable: &Payable, who: &str, now: i64) -> Result<i64, String> {
    if payable.payee.trim().is_empty() {
        return Err("Say who the payment is owed to.".to_owned());
    }
    if payable.amount <= 0.0 {
        return Err("A payment owed is more than zero.".to_owned());
    }
    date_or_empty(&payable.due_on, "due date")?;
    date_or_empty(&payable.paid_on, "date it was paid")?;
    check_text(&[&payable.payee, &payable.what, &payable.note])?;
    match payable.id {
        Some(id) => {
            conn.execute(
                "UPDATE ext_fab_payable SET payee = ?2, what = ?3, amount_cents = ?4, due_on = ?5, paid_on = ?6, note = ?7 WHERE id = ?1",
                params![id, payable.payee.trim(), payable.what.trim(), cents(payable.amount), payable.due_on, payable.paid_on, payable.note.trim()],
            )
            .map_err(err)?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO ext_fab_payable (payee, what, amount_cents, due_on, paid_on, note, recorded_by, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![payable.payee.trim(), payable.what.trim(), cents(payable.amount), payable.due_on, payable.paid_on, payable.note.trim(), who, now],
            )
            .map_err(err)?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn payables(conn: &Connection) -> Result<Vec<Payable>, String> {
    let mut statement = conn
        .prepare("SELECT id, payee, what, amount_cents, due_on, paid_on, note FROM ext_fab_payable ORDER BY paid_on <> '', due_on = '', due_on, id")
        .map_err(err)?;
    let rows = statement
        .query_map([], |row| {
            Ok(Payable { id: Some(row.get(0)?), payee: row.get(1)?, what: row.get(2)?, amount: dollars(row.get(3)?), due_on: row.get(4)?, paid_on: row.get(5)?, note: row.get(6)? })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub fn remove_payable(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM ext_fab_payable WHERE id = ?1", params![id]).map_err(err)?;
    Ok(())
}

/// Unpaid payments due within `days` of today, or already overdue, for the Morning Brief.
pub fn due_soon(conn: &Connection, today: &str, days: i64) -> Result<Vec<(Payable, bool)>, String> {
    let limit = crate::brief::add_days(today, days);
    Ok(payables(conn)?
        .into_iter()
        .filter(|payable| payable.paid_on.is_empty() && !payable.due_on.is_empty() && payable.due_on.as_str() <= limit.as_str())
        .map(|payable| {
            let overdue = payable.due_on.as_str() < today;
            (payable, overdue)
        })
        .collect())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub spent: f64,
    pub to_repay: f64,
    pub owed: f64,
    pub overdue: f64,
}

pub fn totals(list: &[Expense], owed: &[Payable], today: &str) -> Totals {
    let round = |value: f64| (value * 100.0).round() / 100.0;
    Totals {
        spent: round(list.iter().map(|expense| expense.amount).sum()),
        to_repay: round(list.iter().filter(|expense| expense.paid_personally && expense.repaid_on.is_empty()).map(|expense| expense.amount).sum()),
        owed: round(owed.iter().filter(|payable| payable.paid_on.is_empty()).map(|payable| payable.amount).sum()),
        overdue: round(owed.iter().filter(|payable| payable.paid_on.is_empty() && !payable.due_on.is_empty() && payable.due_on.as_str() < today).map(|payable| payable.amount).sum()),
    }
}

/// The expense log in Excel for her accountant: one row per receipt, a total row.
pub fn export(list: &[Expense]) -> Result<Vec<u8>, String> {
    use rust_xlsxwriter::{Format, Formula, Workbook};
    let x = |error: rust_xlsxwriter::XlsxError| error.to_string();
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Expenses").map_err(x)?;
    let bold = Format::new().set_bold();
    let money = Format::new().set_num_format("$#,##0.00");
    for (col, name) in ["Date", "Place", "Amount", "Category", "Business", "Met with", "Purpose", "Paid personally", "Paid back on", "Receipt"].iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, *name, &bold).map_err(x)?;
    }
    for (index, expense) in list.iter().enumerate() {
        let r = index as u32 + 1;
        sheet.write_string(r, 0, &expense.spent_on).map_err(x)?;
        sheet.write_string(r, 1, &expense.place).map_err(x)?;
        sheet.write_number_with_format(r, 2, expense.amount, &money).map_err(x)?;
        sheet.write_string(r, 3, &expense.category).map_err(x)?;
        sheet.write_string(r, 4, &expense.business).map_err(x)?;
        sheet.write_string(r, 5, &expense.met_with).map_err(x)?;
        sheet.write_string(r, 6, &expense.purpose).map_err(x)?;
        sheet.write_string(r, 7, if expense.paid_personally { "Yes" } else { "" }).map_err(x)?;
        sheet.write_string(r, 8, &expense.repaid_on).map_err(x)?;
        sheet.write_string(r, 9, if expense.has_receipt { "On file" } else { "" }).map_err(x)?;
    }
    let last = list.len() as u32 + 1;
    sheet.write_string_with_format(last, 0, "TOTAL", &bold).map_err(x)?;
    sheet.write_formula_with_format(last, 2, Formula::new(format!("=SUM(C2:C{last})")), &money).map_err(x)?;
    sheet.set_column_width(1, 28).map_err(x)?;
    sheet.set_column_width(6, 28).map_err(x)?;
    book.save_to_buffer().map_err(x)
}

fn require_owner(ctx: &Ctx) -> Result<(), String> {
    let owner = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    match &ctx.user {
        Some(user) if user.role != owner => Err("Expenses and payments owed are the owner's.".to_owned()),
        _ => Ok(()),
    }
}

fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned())
}

fn board(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let month: String = opt(input, "month")?;
    let today = crate::production::local_today(input, ctx.now);
    let list = expenses(ctx.conn, &month)?;
    let owed = payables(ctx.conn)?;
    let businesses: Vec<String> = ctx.businesses().map(|rows| rows.into_iter().map(|row| row.name).collect()).unwrap_or_default();
    Ok(json!({ "expenses": list, "payables": owed, "totals": totals(&list, &owed, &today), "categories": CATEGORIES, "businesses": businesses, "today": today }))
}

pub fn run_board(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    board(ctx, input)
}

pub fn run_expense_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let expense: Expense = arg(input, "expense")?;
    let mime: String = opt(input, "receiptMime")?;
    let bytes: Vec<u8> = opt(input, "receipt")?;
    let receipt = (!bytes.is_empty()).then(|| (mime.as_str(), bytes.as_slice()));
    let id = save_expense(ctx.conn, &expense, receipt, &who(ctx), ctx.now)?;
    ctx.audit("ext.spend.expense_save", &format!("expense:{id}"), &format!("${:.2}", expense.amount))?;
    board(ctx, input)
}

/// A receipt photo read by the local model on this computer. Nothing leaves. Returns a draft for
/// her to check; nothing is saved until she saves it.
pub fn run_receipt_read(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let bytes: Vec<u8> = arg(input, "bytes")?;
    crate::importer::picture_mime(&bytes)?;
    let model = crate::importer::vision_model(ctx.conn)?;
    let (post, get) = hub_app_lib::extension::local_http();
    let answer = ctx.ask_local(
        &hub_app_lib::extension::LocalAsk { model: &model, instructions: RECEIPT_INSTRUCTIONS, text: "", images: &[bytes], json: true, purpose: "read a receipt" },
        post,
        get,
    )?;
    let start = answer.find('{').ok_or("The local model gave no answer. Type the receipt in.")?;
    let end = answer.rfind('}').ok_or("The local model gave no answer. Type the receipt in.")?;
    let mut draft: Value = serde_json::from_str(&answer[start..=end]).map_err(|_| "The receipt could not be read. Type it in.".to_owned())?;
    for key in ["place", "category", "spentOn"] {
        if draft[key].as_str().is_some_and(has_card_like_number) {
            draft[key] = json!("");
        }
    }
    Ok(json!({ "draft": draft }))
}

pub fn run_receipt(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let (mime, bytes) = receipt(ctx.conn, arg(input, "id")?)?;
    Ok(json!({ "mime": mime, "bytes": bytes }))
}

pub fn run_expense_remove(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    remove_expense(ctx.conn, id)?;
    ctx.audit("ext.spend.expense_remove", &format!("expense:{id}"), "removed")?;
    board(ctx, input)
}

pub fn run_payable_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let payable: Payable = arg(input, "payable")?;
    let id = save_payable(ctx.conn, &payable, &who(ctx), ctx.now)?;
    ctx.audit("ext.spend.payable_save", &format!("payable:{id}"), &format!("${:.2}", payable.amount))?;
    board(ctx, input)
}

pub fn run_payable_remove(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    remove_payable(ctx.conn, id)?;
    ctx.audit("ext.spend.payable_remove", &format!("payable:{id}"), "removed")?;
    board(ctx, input)
}

pub fn run_export(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let month: String = opt(input, "month")?;
    let list = expenses(ctx.conn, &month)?;
    let bytes = export(&list)?;
    ctx.audit("ext.spend.export", "ext_fab_expense", &format!("{} expenses", list.len()))?;
    let name = if month.is_empty() { "Expenses.xlsx".to_owned() } else { format!("Expenses-{month}.xlsx") };
    Ok(json!({ "fileName": name, "mime": "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "bytes": bytes }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lunch() -> Expense {
        Expense { spent_on: "2026-12-10".into(), place: "SYNTHETIC Cafe, Sometown".into(), amount: 42.5, category: "Meals and meetings".into(), business: "SYNTHETIC Merch".into(), met_with: "SYNTHETIC Buyer".into(), paid_personally: true, ..Expense::default() }
    }

    #[test]
    fn expenses_keep_receipts_and_what_she_is_owed_back_and_never_a_card_number() {
        let conn = crate::money::test_db();
        let photo = [0xFF, 0xD8, 0xFF, 0xE0, 9];
        let id = save_expense(&conn, &lunch(), Some(("image/jpeg", &photo)), "owner", 1).unwrap();
        save_expense(&conn, &Expense { spent_on: "2026-11-02".into(), place: "SYNTHETIC Post".into(), amount: 12.0, ..Expense::default() }, None, "owner", 1).unwrap();
        assert!(save_expense(&conn, &Expense { purpose: "card 4111 1111 1111 1111".into(), ..lunch() }, None, "owner", 1).is_err());
        assert!(save_expense(&conn, &Expense { spent_on: "soon".into(), ..lunch() }, None, "owner", 1).is_err());
        assert_eq!(receipt(&conn, id).unwrap(), ("image/jpeg".to_owned(), photo.to_vec()));
        let december = expenses(&conn, "2026-12").unwrap();
        assert_eq!(december.len(), 1);
        let all = expenses(&conn, "").unwrap();
        let t = totals(&all, &[], "2026-12-16");
        assert_eq!((t.spent, t.to_repay), (54.5, 42.5));
        save_expense(&conn, &Expense { id: Some(id), repaid_on: "2026-12-15".into(), ..lunch() }, None, "owner", 2).unwrap();
        assert_eq!(totals(&expenses(&conn, "").unwrap(), &[], "2026-12-16").to_repay, 0.0);
        assert!(export(&all).unwrap().starts_with(b"PK"));
    }

    #[test]
    fn payments_owed_come_due_and_go_overdue() {
        let conn = crate::money::test_db();
        save_payable(&conn, &Payable { payee: "SYNTHETIC Movers".into(), amount: 300.0, due_on: "2026-12-14".into(), ..Payable::default() }, "owner", 1).unwrap();
        save_payable(&conn, &Payable { payee: "SYNTHETIC Domains".into(), amount: 20.0, due_on: "2026-12-20".into(), ..Payable::default() }, "owner", 1).unwrap();
        save_payable(&conn, &Payable { payee: "SYNTHETIC Later".into(), amount: 5.0, due_on: "2027-03-01".into(), ..Payable::default() }, "owner", 1).unwrap();
        assert!(save_payable(&conn, &Payable { payee: "".into(), amount: 1.0, ..Payable::default() }, "owner", 1).is_err());
        let due = due_soon(&conn, "2026-12-16", 7).unwrap();
        assert_eq!(due.iter().map(|(payable, overdue)| (payable.payee.as_str(), *overdue)).collect::<Vec<_>>(), vec![("SYNTHETIC Movers", true), ("SYNTHETIC Domains", false)]);
        let t = totals(&[], &payables(&conn).unwrap(), "2026-12-16");
        assert_eq!((t.owed, t.overdue), (325.0, 300.0));
    }
}
