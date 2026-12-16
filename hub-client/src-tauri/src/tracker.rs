//! Job cost tracker in the owner's own columns (her FAB-Job_Costs.xlsx): one row per job with
//! revenue, every cost in its column, net profit, margin and, for the owner only, commission.
//! Live jobs come from the Hub invoices, purchase orders and the costs added on Production. Jobs
//! from before FAB Intel come in from her workbook. The export writes her layout and formulas.

use std::io::Cursor;

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};

use crate::cmd::{arg, out, Ctx};
use crate::hub::HubReads;
use crate::money::{cents, dollars};
use crate::orders;

pub const PART: &str = crate::production::PART;
pub const PAGE: &str = "ext.production.tracker";
pub const MIGRATION: &str = include_str!("../migrations/008_job_tracker.sql");

/// Where an added cost goes in her sheet.
pub const COST_CATEGORIES: &[(&str, &str)] = &[
    ("vendor", "Vendor cost"),
    ("decoration", "Decoration fee"),
    ("digitizing", "Digitizing fee"),
    ("setup", "Set up fee"),
    ("less_than_min", "Less than minimum"),
    ("shipping", "Shipping cost"),
    ("additional", "Additional fees"),
];

/// Her commission rule: a third of net profit (owner answers, Nov 23).
const COMMISSION_SHARE: f64 = 1.0 / 3.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// "app" for a job in FAB Intel, "imported" for one from her workbook.
    pub source: &'static str,
    pub invoice_id: Option<i64>,
    pub order_date: String,
    pub job_no: String,
    pub client: String,
    pub total_sale: Option<f64>,
    pub sales_tax: f64,
    pub shipping_billed: f64,
    pub net_revenue: Option<f64>,
    pub vendor1: String,
    pub vendor1_cost: f64,
    pub vendor2: String,
    pub vendor2_cost: f64,
    pub decoration_type: String,
    pub decoration_fee: f64,
    pub digitizing_fee: f64,
    pub setup_fee: f64,
    pub less_than_min: f64,
    pub shipping_cost: f64,
    pub additional_fees: f64,
    pub fee_notes: String,
    pub total_costs: Option<f64>,
    pub net_profit: Option<f64>,
    pub margin: Option<f64>,
    /// Owner only. None for everyone else.
    pub commission: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub net_revenue: f64,
    pub total_costs: f64,
    pub net_profit: f64,
    pub margin: Option<f64>,
    pub jobs: usize,
    pub commission: Option<f64>,
}

/// Cents per column, then the derived columns as her sheet computes them.
#[derive(Default)]
struct Cents {
    total_sale: Option<i64>,
    tax: i64,
    shipping_billed: i64,
    vendor1: i64,
    vendor2: i64,
    decoration: i64,
    digitizing: i64,
    setup: i64,
    ltm: i64,
    shipping_cost: i64,
    additional: i64,
}

fn finish(mut row: Row, c: &Cents, owner: bool) -> Row {
    row.total_sale = c.total_sale.map(dollars);
    row.sales_tax = dollars(c.tax);
    row.shipping_billed = dollars(c.shipping_billed);
    row.vendor1_cost = dollars(c.vendor1);
    row.vendor2_cost = dollars(c.vendor2);
    row.decoration_fee = dollars(c.decoration);
    row.digitizing_fee = dollars(c.digitizing);
    row.setup_fee = dollars(c.setup);
    row.less_than_min = dollars(c.ltm);
    row.shipping_cost = dollars(c.shipping_cost);
    row.additional_fees = dollars(c.additional);
    // Her sheet leaves a row blank until there is a sale: H = E - F, U = sum of costs, V = H - U.
    if let Some(sale) = c.total_sale {
        let net = sale - c.tax;
        let costs = c.vendor1 + c.vendor2 + c.decoration + c.digitizing + c.setup + c.ltm + c.shipping_cost + c.additional;
        let profit = net - costs;
        row.net_revenue = Some(dollars(net));
        row.total_costs = Some(dollars(costs));
        row.net_profit = Some(dollars(profit));
        row.margin = (net > 0).then(|| profit as f64 / net as f64);
        row.commission = owner.then(|| (profit as f64 * COMMISSION_SHARE).round() / 100.0);
    }
    row
}

fn civil(days: i64) -> String {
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

/// One live job: an invoice with its follow-ups, its purchase orders and its added costs.
pub fn job_row(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, owner: bool) -> Result<Row, String> {
    let invoice = hub.invoice(invoice_id)?;
    let contact = hub.contact(invoice.contact_id).ok();
    let client = match &contact {
        Some(contact) if !contact.company.trim().is_empty() => contact.company.clone(),
        Some(contact) => contact.name.clone(),
        None => String::new(),
    };
    let mut c = Cents { total_sale: Some(cents(invoice.total)), tax: cents(invoice.extras), ..Cents::default() };
    for id in hub.invoice_ids()? {
        let follow = hub.invoice(id)?;
        if follow.parent_number.as_deref() == Some(invoice.number.as_str()) {
            c.total_sale = c.total_sale.map(|sale| sale + cents(follow.total));
            c.tax += cents(follow.extras);
            c.shipping_billed += follow.lines.iter().map(|line| (line.qty * cents(line.unit_price) as f64).round() as i64).sum::<i64>();
        }
    }
    // Which purchase order covers each line.
    let pos = orders::rows(conn, Some(invoice_id))?;
    let mut covered: Vec<(i64, String)> = Vec::new();
    let mut vendor_order: Vec<String> = Vec::new();
    for po in pos.iter().rev() {
        let label = format!("{} {}", po.vendor, po.number);
        for line in orders::get(conn, po.id)?.lines {
            covered.push((line.invoice_line, label.clone()));
        }
        vendor_order.push(label);
    }
    let mut vendors: Vec<(String, i64)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for (index, line) in invoice.lines.iter().enumerate() {
        let cost = (line.qty * cents(line.unit_cost) as f64).round() as i64;
        let label = line.label.to_lowercase();
        if label.starts_with("shipping") {
            c.shipping_billed += (line.qty * cents(line.unit_price) as f64).round() as i64;
            c.shipping_cost += cost;
            continue;
        }
        match line.kind.as_str() {
            "decoration" => c.decoration += cost,
            "setup" => c.setup += cost,
            "fee" if label.starts_with("digitizing") => c.digitizing += cost,
            "fee" if label.starts_with("less than minimum") => c.ltm += cost,
            "fee" => {
                c.additional += cost;
                if cost > 0 {
                    notes.push(line.label.clone());
                }
            }
            _ => {
                let vendor = covered.iter().find(|(at, _)| *at == index as i64).map(|(_, label)| label.clone()).unwrap_or_else(|| "No purchase order".to_owned());
                match vendors.iter_mut().find(|(name, _)| *name == vendor) {
                    Some((_, total)) => *total += cost,
                    None => vendors.push((vendor, cost)),
                }
            }
        }
    }
    vendors.sort_by_key(|(name, _)| vendor_order.iter().position(|known| known == name).unwrap_or(usize::MAX));
    let mut statement = conn.prepare("SELECT label, amount_cents, category FROM ext_fab_job_cost WHERE invoice_id = ?1 ORDER BY id").map_err(|e| e.to_string())?;
    let extras: Vec<(String, i64, String)> = statement
        .query_map(params![invoice_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(|e| e.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    for (label, amount, category) in extras {
        match category.as_str() {
            "vendor" => match vendors.iter_mut().find(|(name, _)| name.starts_with(&label)) {
                Some((_, total)) => *total += amount,
                None => vendors.push((label, amount)),
            },
            "decoration" => c.decoration += amount,
            "digitizing" => c.digitizing += amount,
            "setup" => c.setup += amount,
            "less_than_min" => c.ltm += amount,
            "shipping" => c.shipping_cost += amount,
            _ => {
                c.additional += amount;
                notes.push(label);
            }
        }
    }
    // Her UPS invoices: charges matched to this job are its shipping cost.
    let ups = crate::shipping::job_cents(conn, invoice_id)?;
    if ups > 0 {
        c.shipping_cost += ups;
    }
    let (vendor1, vendor1_cost) = vendors.first().cloned().unwrap_or_default();
    let rest = vendors.iter().skip(1);
    let vendor2 = rest.clone().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(" + ");
    c.vendor1 = vendor1_cost;
    c.vendor2 = rest.map(|(_, cost)| cost).sum();
    let decoration_type = decoration_type(conn, invoice_id, &invoice.lines)?;
    let row = Row {
        source: "app",
        invoice_id: Some(invoice_id),
        order_date: civil(invoice.created_at.div_euclid(86_400)),
        job_no: invoice.number.clone(),
        client: [client, invoice.title.clone()].into_iter().filter(|part| !part.trim().is_empty()).collect::<Vec<_>>().join(", "),
        vendor1,
        vendor2,
        decoration_type,
        fee_notes: notes.join("; "),
        ..Row::default()
    };
    Ok(finish(row, &c, owner))
}

/// The job's own decoration type, or the decoration methods on its lines.
fn decoration_type(conn: &Connection, invoice_id: i64, lines: &[crate::hub::ExtLine]) -> Result<String, String> {
    let set: Option<String> = conn
        .query_row("SELECT decoration_type FROM ext_fab_job WHERE invoice_id = ?1", params![invoice_id], |row| row.get(0))
        .ok()
        .filter(|value: &String| !value.trim().is_empty());
    if let Some(set) = set {
        return Ok(set);
    }
    let mut statement = conn.prepare("SELECT DISTINCT name FROM ext_fab_deco_method").map_err(|e| e.to_string())?;
    let methods: Vec<String> = statement.query_map([], |row| row.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    let mut found: Vec<String> = Vec::new();
    for line in lines.iter().filter(|line| line.kind == "decoration") {
        if let Some(method) = methods.iter().filter(|method| line.label.starts_with(method.as_str())).max_by_key(|method| method.len()) {
            if !found.contains(method) {
                found.push(method.clone());
            }
        }
    }
    Ok(found.join(", "))
}

pub fn set_decoration_type(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, value: &str, now: i64) -> Result<(), String> {
    crate::production::open_job(conn, hub, invoice_id, now)?;
    conn.execute("UPDATE ext_fab_job SET decoration_type = ?2, updated_at = ?3 WHERE invoice_id = ?1", params![invoice_id, value.trim(), now]).map_err(|e| e.to_string())?;
    Ok(())
}

fn history(conn: &Connection, owner: bool) -> Result<Vec<Row>, String> {
    let mut statement = conn
        .prepare(
            "SELECT job_no, order_date, client, total_sale_cents, sales_tax_cents, shipping_billed_cents, vendor1, vendor1_cents, vendor2, vendor2_cents, \
             decoration_type, decoration_cents, digitizing_cents, setup_cents, less_than_min_cents, shipping_cost_cents, additional_cents, fee_notes \
             FROM ext_fab_job_history ORDER BY order_date = '', order_date, id",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |row| {
            let c = Cents {
                total_sale: row.get(3)?,
                tax: row.get(4)?,
                shipping_billed: row.get(5)?,
                vendor1: row.get(7)?,
                vendor2: row.get(9)?,
                decoration: row.get(11)?,
                digitizing: row.get(12)?,
                setup: row.get(13)?,
                ltm: row.get(14)?,
                shipping_cost: row.get(15)?,
                additional: row.get(16)?,
            };
            let base = Row {
                source: "imported",
                job_no: row.get(0)?,
                order_date: row.get(1)?,
                client: row.get(2)?,
                vendor1: row.get(6)?,
                vendor2: row.get(8)?,
                decoration_type: row.get(10)?,
                fee_notes: row.get(17)?,
                ..Row::default()
            };
            Ok(finish(base, &c, owner))
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

/// Every job, hers from before and the ones in FAB Intel, with the totals her sheet shows on top.
pub fn board(conn: &Connection, hub: &dyn HubReads, owner: bool) -> Result<(Vec<Row>, Totals), String> {
    let mut live = Vec::new();
    for id in hub.invoice_ids()? {
        let invoice = hub.invoice(id)?;
        if invoice.parent_number.is_none() {
            live.push(job_row(conn, hub, id, owner)?);
        }
    }
    // A workbook exported from FAB Intel and imported again holds its own jobs: the live row wins.
    let mut rows: Vec<Row> = history(conn, owner)?.into_iter().filter(|old| !live.iter().any(|row| row.job_no == old.job_no)).collect();
    rows.extend(live);
    let net: f64 = rows.iter().filter_map(|row| row.net_revenue).sum();
    let costs: f64 = rows.iter().filter_map(|row| row.total_costs).sum();
    let profit: f64 = rows.iter().filter_map(|row| row.net_profit).sum();
    let round = |value: f64| (value * 100.0).round() / 100.0;
    let totals = Totals {
        net_revenue: round(net),
        total_costs: round(costs),
        net_profit: round(profit),
        margin: (net > 0.0).then(|| profit / net),
        jobs: rows.iter().filter(|row| !row.job_no.is_empty()).count(),
        // Her sheet sums the unrounded thirds, which is a third of the summed profit.
        commission: owner.then(|| round(profit * COMMISSION_SHARE)),
    };
    Ok((rows, totals))
}

fn cell_text(cell: &calamine::Data) -> String {
    match cell {
        calamine::Data::String(text) => text.trim().to_owned(),
        calamine::Data::Float(value) => format!("{value}"),
        calamine::Data::Int(value) => value.to_string(),
        calamine::Data::DateTime(value) => civil(value.as_f64().floor() as i64 - 25_569),
        calamine::Data::DateTimeIso(text) => text.chars().take(10).collect(),
        _ => String::new(),
    }
}

fn cell_cents(cell: Option<&calamine::Data>) -> Option<i64> {
    match cell? {
        calamine::Data::Float(value) => Some(cents(*value)),
        calamine::Data::Int(value) => Some(*value * 100),
        calamine::Data::String(text) => text.trim().trim_start_matches('$').replace(',', "").parse::<f64>().ok().map(cents),
        _ => None,
    }
}

/// Reads her job cost workbook: finds the header row by its "Job / Order #" column, reads each
/// job below it by column name until the TOTAL row, and keeps each as she entered it. A job
/// number already imported is replaced, so a second import of the same file changes nothing.
pub fn import(conn: &Connection, bytes: &[u8], who: &str, now: i64) -> Result<usize, String> {
    use calamine::Reader;
    let mut book = calamine::open_workbook_auto_from_rs(Cursor::new(bytes.to_vec())).map_err(|_| "That file is not a workbook FAB Intel can read.".to_owned())?;
    let range = book.worksheet_range_at(0).ok_or("The workbook has no sheet.")?.map_err(|e| e.to_string())?;
    let rows: Vec<&[calamine::Data]> = range.rows().collect();
    let header_at = rows
        .iter()
        .position(|row| row.iter().any(|cell| cell_text(cell).eq_ignore_ascii_case("Job / Order #")))
        .ok_or("No column named Job / Order # in the first sheet.")?;
    let header: Vec<String> = rows[header_at].iter().map(|cell| cell_text(cell).to_lowercase()).collect();
    let col = |starts: &str| header.iter().position(|name| name.starts_with(starts));
    let at = |row: &[calamine::Data], index: Option<usize>| index.and_then(|index| row.get(index)).map(cell_text).unwrap_or_default();
    let money = |row: &[calamine::Data], index: Option<usize>| index.and_then(|index| cell_cents(row.get(index)));
    let (date, job, client, sale, tax, ship_billed) = (col("order date"), col("job / order"), col("client"), col("total sale"), col("sales tax"), col("shipping billed"));
    let (v1, v1c, v2, v2c) = (col("vendor 1 &"), col("vendor 1 cost"), col("vendor 2 &"), col("vendor 2 cost"));
    let (deco_type, deco, digit, setup, ltm, ship_cost, extra, notes) =
        (col("decoration type"), col("decoration fee"), col("digitizing"), col("set up"), col("less than min"), col("shipping cost"), col("additional fees"), col("fee notes"));
    let mut count = 0;
    for row in rows.iter().skip(header_at + 1) {
        if row.iter().any(|cell| cell_text(cell).to_uppercase().starts_with("TOTAL")) {
            break;
        }
        let job_no = at(row, job);
        let client_name = at(row, client);
        if job_no.is_empty() || client_name.is_empty() {
            continue;
        }
        let clean = |text: String| if text.trim() == "\u{2014}" || text.trim() == "-" { String::new() } else { text };
        conn.execute(
            "INSERT INTO ext_fab_job_history (job_no, order_date, client, total_sale_cents, sales_tax_cents, shipping_billed_cents, vendor1, vendor1_cents, \
             vendor2, vendor2_cents, decoration_type, decoration_cents, digitizing_cents, setup_cents, less_than_min_cents, shipping_cost_cents, additional_cents, \
             fee_notes, imported_by, imported_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20) \
             ON CONFLICT(job_no) DO UPDATE SET order_date = excluded.order_date, client = excluded.client, total_sale_cents = excluded.total_sale_cents, \
             sales_tax_cents = excluded.sales_tax_cents, shipping_billed_cents = excluded.shipping_billed_cents, vendor1 = excluded.vendor1, \
             vendor1_cents = excluded.vendor1_cents, vendor2 = excluded.vendor2, vendor2_cents = excluded.vendor2_cents, decoration_type = excluded.decoration_type, \
             decoration_cents = excluded.decoration_cents, digitizing_cents = excluded.digitizing_cents, setup_cents = excluded.setup_cents, \
             less_than_min_cents = excluded.less_than_min_cents, shipping_cost_cents = excluded.shipping_cost_cents, additional_cents = excluded.additional_cents, \
             fee_notes = excluded.fee_notes, imported_by = excluded.imported_by, imported_at = excluded.imported_at",
            params![
                job_no,
                at(row, date),
                client_name,
                money(row, sale),
                money(row, tax).unwrap_or(0),
                money(row, ship_billed).unwrap_or(0),
                clean(at(row, v1)),
                money(row, v1c).unwrap_or(0),
                clean(at(row, v2)),
                money(row, v2c).unwrap_or(0),
                clean(at(row, deco_type)),
                money(row, deco).unwrap_or(0),
                money(row, digit).unwrap_or(0),
                money(row, setup).unwrap_or(0),
                money(row, ltm).unwrap_or(0),
                money(row, ship_cost).unwrap_or(0),
                money(row, extra).unwrap_or(0),
                clean(at(row, notes)),
                who,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        count += 1;
    }
    Ok(count)
}

/// Her workbook layout: title, the totals row, the column groups, her headers, one row per job with
/// her formulas for net revenue, total costs, net profit and margin, and a TOTAL / SUMMARY row.
/// The commission column is written for the owner only.
pub fn export(rows: &[Row], owner: bool) -> Result<Vec<u8>, String> {
    use rust_xlsxwriter::{Format, Formula, Workbook};
    let x = |error: rust_xlsxwriter::XlsxError| error.to_string();
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Job Costs Tracker").map_err(x)?;
    let bold = Format::new().set_bold();
    let title = Format::new().set_bold().set_font_size(16);
    let money = Format::new().set_num_format("$#,##0.00");
    let percent = Format::new().set_num_format("0.0%");
    let date = Format::new().set_num_format("mm/dd/yyyy");
    sheet.write_string_with_format(1, 1, "JOB COSTING & SALES PROFITABILITY TRACKER", &title).map_err(x)?;
    sheet.write_string(2, 1, "Comprehensive tracker for custom merchandise: revenue, multi-vendor blanks, decoration & net margins").map_err(x)?;
    let first = 9u32;
    let last = first + rows.len().max(1) as u32 - 1;
    for (col, label, formula, format) in [
        (1u16, "TOTAL NET REVENUE", format!("=SUM(H{first}:H{last})"), &money),
        (3, "TOTAL JOB COSTS", format!("=SUM(U{first}:U{last})"), &money),
        (5, "NET PROFIT", format!("=SUM(V{first}:V{last})"), &money),
        (7, "PROFIT MARGIN", "=IFERROR(F5/B5, 0)".to_owned(), &percent),
        (9, "TOTAL JOBS", format!("=COUNTA(C{first}:C{last})"), &bold),
    ] {
        sheet.write_string_with_format(3, col, label, &bold).map_err(x)?;
        sheet.write_formula_with_format(4, col, Formula::new(formula), format).map_err(x)?;
    }
    for (col, label) in [(1u16, "ORDER INFORMATION"), (4, "CUSTOMER BILLING & REVENUE"), (8, "BLANK GOODS / COGS (MULTI-VENDOR)"), (12, "DECORATION DETAILS"), (14, "AUXILIARY & FULFILLMENT FEES"), (20, "PROFITABILITY SUMMARY")] {
        sheet.write_string_with_format(6, col, label, &bold).map_err(x)?;
    }
    let mut headers = vec![
        "Order Date", "Job / Order #", "Client / Project Name", "Total Sale ($)", "Sales Tax ($)", "Shipping Billed ($)", "Net Revenue ($)", "Vendor 1 & PO #",
        "Vendor 1 Cost ($)", "Vendor 2 & PO #", "Vendor 2 Cost ($)", "Decoration Type", "Decoration Fee ($)", "Digitizing Fee ($)", "Set Up Fee ($)",
        "Less Than Min ($)", "Shipping Cost ($)", "Additional Fees ($)", "Fee Notes / Reason", "Total Job Costs ($)", "Net Profit ($)", "Profit Margin (%)",
    ];
    if owner {
        sheet.write_string_with_format(6, 24, "COMMISSION", &bold).map_err(x)?;
        headers.push("");
        headers.push("Commission ($)");
    }
    for (index, header) in headers.iter().enumerate() {
        sheet.write_string_with_format(7, 1 + index as u16, *header, &bold).map_err(x)?;
    }
    for (offset, row) in rows.iter().enumerate() {
        let r = first - 1 + offset as u32;
        let n = r + 1;
        if let Ok(day) = rust_xlsxwriter::ExcelDateTime::parse_from_str(&row.order_date) {
            sheet.write_datetime_with_format(r, 1, &day, &date).map_err(x)?;
        }
        sheet.write_string(r, 2, &row.job_no).map_err(x)?;
        sheet.write_string(r, 3, &row.client).map_err(x)?;
        if let Some(sale) = row.total_sale {
            sheet.write_number_with_format(r, 4, sale, &money).map_err(x)?;
        }
        for (col, value) in [(5u16, row.sales_tax), (6, row.shipping_billed), (9, row.vendor1_cost), (11, row.vendor2_cost), (13, row.decoration_fee), (14, row.digitizing_fee), (15, row.setup_fee), (16, row.less_than_min), (17, row.shipping_cost), (18, row.additional_fees)] {
            sheet.write_number_with_format(r, col, value, &money).map_err(x)?;
        }
        sheet.write_string(r, 8, &row.vendor1).map_err(x)?;
        sheet.write_string(r, 10, &row.vendor2).map_err(x)?;
        sheet.write_string(r, 12, &row.decoration_type).map_err(x)?;
        sheet.write_string(r, 19, &row.fee_notes).map_err(x)?;
        sheet.write_formula_with_format(r, 7, Formula::new(format!("=IF(ISBLANK(E{n}), \"\", E{n}-N(F{n}))")), &money).map_err(x)?;
        sheet.write_formula_with_format(r, 20, Formula::new(format!("=IF(ISBLANK(E{n}), \"\", SUM(J{n}, L{n}, N{n}, O{n}, P{n}, Q{n}, R{n}, S{n}))")), &money).map_err(x)?;
        sheet.write_formula_with_format(r, 21, Formula::new(format!("=IF(ISBLANK(E{n}), \"\", H{n}-U{n})")), &money).map_err(x)?;
        sheet.write_formula_with_format(r, 22, Formula::new(format!("=IF(OR(ISBLANK(E{n}), H{n}<=0), \"\", IFERROR(V{n}/H{n}, 0))")), &percent).map_err(x)?;
        if owner {
            sheet.write_formula_with_format(r, 24, Formula::new(format!("=IF(OR(ISBLANK(E{n}), V{n}=\"\"), \"\", V{n}/3)")), &money).map_err(x)?;
        }
    }
    let total_row = last;
    sheet.write_string_with_format(total_row, 1, "TOTAL / SUMMARY", &bold).map_err(x)?;
    let mut sums = vec![('E', 4u16), ('F', 5), ('G', 6), ('H', 7), ('J', 9), ('L', 11), ('N', 13), ('O', 14), ('P', 15), ('Q', 16), ('R', 17), ('S', 18), ('U', 20), ('V', 21)];
    if owner {
        sums.push(('Y', 24));
    }
    for (letter, col) in sums {
        sheet.write_formula_with_format(total_row, col, Formula::new(format!("=SUM({letter}{first}:{letter}{last})")), &money).map_err(x)?;
    }
    sheet.write_formula_with_format(total_row, 22, Formula::new(format!("=IFERROR(V{n}/H{n}, 0)", n = total_row + 1)), &percent).map_err(x)?;
    sheet.set_column_width(3, 30).map_err(x)?;
    sheet.set_column_width(8, 24).map_err(x)?;
    sheet.set_column_width(19, 24).map_err(x)?;
    book.save_to_buffer().map_err(x)
}

fn is_owner(ctx: &Ctx) -> bool {
    let owner = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    ctx.user.as_ref().map_or(true, |user| user.role == owner)
}

pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    let owner = is_owner(ctx);
    let (rows, totals) = board(ctx.conn, ctx, owner)?;
    Ok(json!({ "rows": rows, "totals": totals, "owner": owner, "categories": COST_CATEGORIES.iter().map(|(id, label)| json!({ "id": id, "label": label })).collect::<Vec<_>>() }))
}

pub fn run_import(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let bytes: Vec<u8> = arg(input, "bytes")?;
    let who = ctx.user.as_ref().map(|user| user.id.clone()).unwrap_or_else(|| "owner".to_owned());
    let count = import(ctx.conn, &bytes, &who, ctx.now)?;
    ctx.audit("ext.production.tracker_import", "ext_fab_job_history", &format!("{count} jobs"))?;
    run_board(ctx, input).map(|mut value| {
        value["imported"] = json!(count);
        value
    })
}

pub fn run_export(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    // Her rule: staff never download client or vendor lists. The workbook names every client.
    if !is_owner(ctx) {
        return Err("Only the owner downloads the job cost workbook.".to_owned());
    }
    let owner = true;
    let (rows, _) = board(ctx.conn, ctx, owner)?;
    let bytes = export(&rows, owner)?;
    ctx.audit("ext.production.tracker_export", "ext_fab_job_history", &format!("{} jobs", rows.len()))?;
    out(json!({ "fileName": "FAB-Job_Costs.xlsx", "mime": "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "bytes": bytes }))
}

pub fn run_decoration_type(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let value: String = arg(input, "decorationType")?;
    set_decoration_type(ctx.conn, ctx, id, &value, ctx.now)?;
    run_board(ctx, input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};

    fn deco(label: &str, kind: &str, cost: f64) -> crate::hub::ExtLine {
        let mut out = line(label, 1.0, cost, cost * 2.0);
        out.kind = kind.to_owned();
        out
    }

    #[test]
    fn a_live_job_lands_in_her_columns_and_her_sums() {
        let conn = crate::money::test_db();
        let mut job = invoice(1, "INV-0001", vec![line("SYNTHETIC jacket", 2.0, 22.95, 50.0), deco("Embroidery Left chest", "decoration", 18.0), deco("Digitizing", "fee", 25.0), deco("Less than minimum", "fee", 15.0), deco("Shipping", "shipping", 0.0)]);
        job.lines[4].unit_price = 20.0;
        job.total = 146.75;
        job.extras = 6.99;
        let hub = FakeHub { invoices: vec![job], ..FakeHub::default() };
        orders::make(&conn, &hub, 1, &[orders::Assignment { line: 0, vendor: "SYNTHETIC Wear".to_owned() }], "", "staff", 1).unwrap();
        crate::production::add_cost(&conn, &hub, 1, "Freight in", 20.0, "staff", 2).unwrap();
        conn.execute("UPDATE ext_fab_job_cost SET category = 'shipping'", []).unwrap();
        let row = job_row(&conn, &hub, 1, true).unwrap();
        assert_eq!((row.vendor1.as_str(), row.vendor1_cost), ("SYNTHETIC Wear INV-0001-PO1", 45.9));
        assert_eq!((row.decoration_fee, row.digitizing_fee, row.less_than_min, row.shipping_cost), (18.0, 25.0, 15.0, 20.0));
        assert_eq!(row.shipping_billed, 20.0);
        assert_eq!(row.net_revenue, Some(139.76));
        assert_eq!(row.total_costs, Some(123.9));
        assert_eq!(row.net_profit, Some(15.86));
        assert_eq!(row.commission, Some(5.29));
        assert_eq!(job_row(&conn, &hub, 1, false).unwrap().commission, None, "commission is the owner's only");
    }

    #[test]
    fn her_workbook_comes_in_and_goes_out_in_her_layout() {
        let rows = vec![
            Row { job_no: "#6".into(), client: "SYNTHETIC Club".into(), order_date: "2026-07-06".into(), ..Row::default() },
        ];
        let mut first = finish(rows[0].clone(), &Cents { total_sale: Some(36_750), shipping_billed: 10_000, vendor1: 14_000, setup: 3_500, shipping_cost: 10_000, additional: 1_375, ..Cents::default() }, true);
        first.vendor1 = "SYNTHETIC Promo".into();
        first.decoration_type = "Screen Printing".into();
        first.fee_notes = "Tax Exempt/Expedite fee".into();
        assert_eq!((first.net_revenue, first.total_costs, first.net_profit), (Some(367.5), Some(288.75), Some(78.75)));
        let bytes = export(&[first.clone(), Row { job_no: "#7".into(), client: "SYNTHETIC Bar".into(), ..Row::default() }], true).unwrap();
        // Read it back as her workbook: the import finds her headers and keeps her numbers.
        let conn = crate::money::test_db();
        assert_eq!(import(&conn, &bytes, "owner", 1).unwrap(), 2);
        assert_eq!(import(&conn, &bytes, "owner", 2).unwrap(), 2, "a second import replaces, it does not add");
        let back = history(&conn, true).unwrap();
        assert_eq!(back.len(), 2);
        let six = back.iter().find(|row| row.job_no == "#6").unwrap();
        assert_eq!((six.order_date.as_str(), six.total_sale, six.net_profit), ("2026-07-06", Some(367.5), Some(78.75)));
        assert_eq!((six.vendor1.as_str(), six.decoration_type.as_str(), six.fee_notes.as_str()), ("SYNTHETIC Promo", "Screen Printing", "Tax Exempt/Expedite fee"));
        let seven = back.iter().find(|row| row.job_no == "#7").unwrap();
        assert_eq!(seven.net_profit, None, "no sale yet, so the row stays blank like hers");
        assert!(import(&conn, b"not a workbook", "owner", 3).is_err());
    }

    /// Reads the owner's own workbook from outside the repo and prints what came in, for checking
    /// by hand against her sheet. Run with FAB_TRACKER_SAMPLE=<path> and --ignored --nocapture.
    #[test]
    #[ignore]
    fn print_her_workbook() {
        let path = std::env::var("FAB_TRACKER_SAMPLE").expect("FAB_TRACKER_SAMPLE");
        let conn = crate::money::test_db();
        let count = import(&conn, &std::fs::read(path).unwrap(), "owner", 1).unwrap();
        let rows = history(&conn, true).unwrap();
        println!("imported {count}");
        for row in &rows {
            println!("{} | {} | sale {:?} | net {:?} | costs {:?} | profit {:?} | margin {:?} | comm {:?}", row.order_date, row.job_no, row.total_sale, row.net_revenue, row.total_costs, row.net_profit, row.margin.map(|m| (m * 1000.0).round() / 10.0), row.commission);
        }
        let out = export(&rows, true).unwrap();
        std::fs::write(std::env::var("FAB_TRACKER_OUT").unwrap_or_else(|_| "/dev/null".into()), out).unwrap();
    }
}
