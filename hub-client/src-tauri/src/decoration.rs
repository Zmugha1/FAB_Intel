//! Decoration pricing (R33e). A decorator's price list: for each method, run charges per piece
//! by quantity break and level (colors for print, thousands of stitches for embroidery), and the
//! fees a quote forgets: setup per location or per color, digitizing, color change, less than
//! minimum, artwork and rush. A decoration turns into quote lines here, in code, in cents, and
//! every fee is its own line so the person sees it and can take it off.
//!
//! Decorator price lists are confidential. They live on the client's machine only.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::money::{cents, dollars, Line as QuoteLine};

/// What a run charge's level counts.
pub const LEVEL_KINDS: &[&str] = &["none", "colors", "stitches_k"];
/// What a setup fee is charged per.
pub const SETUP_PER: &[&str] = &["location", "color"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunCharge {
    pub qty_from: i64,
    /// The highest level this row covers, such as 3 colors or 10 thousand stitches. 0: any.
    pub level_up_to: i64,
    /// Dollars per piece.
    pub cost: f64,
    pub price: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Method {
    pub id: Option<i64>,
    pub name: String,
    pub level_kind: String,
    pub minimum_qty: i64,
    pub setup_cost: f64,
    pub setup_price: f64,
    pub setup_per: String,
    pub digitizing_cost: f64,
    pub digitizing_price: f64,
    pub color_change_cost: f64,
    pub color_change_price: f64,
    pub ltm_cost: f64,
    pub ltm_price: f64,
    pub artwork_price: f64,
    pub rush_percent: f64,
    pub runs: Vec<RunCharge>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Decorator {
    pub id: Option<i64>,
    pub name: String,
    pub notes: String,
    /// The date on the price list, as the decorator printed it.
    pub list_date: String,
    pub methods: Vec<Method>,
}

/// One place on the item: "Left chest", 3 colors or 8 thousand stitches.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Location {
    pub name: String,
    pub level: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DecorationAsk {
    pub method_id: i64,
    pub qty: f64,
    pub locations: Vec<Location>,
    pub new_digitizing: bool,
    pub color_changes: i64,
    pub artwork: bool,
    pub rush: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecorationOut {
    pub lines: Vec<QuoteLine>,
    pub notes: Vec<String>,
    pub under_minimum: bool,
}

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

fn money_ok(values: &[f64]) -> bool {
    values.iter().all(|value| value.is_finite() && *value >= 0.0)
}

fn check(decorator: &Decorator) -> Result<(), String> {
    if decorator.name.trim().is_empty() {
        return Err("A decorator needs a name.".to_owned());
    }
    let mut names = std::collections::HashSet::new();
    for method in &decorator.methods {
        let name = method.name.trim();
        if name.is_empty() {
            return Err("A method needs a name, such as Embroidery.".to_owned());
        }
        if !names.insert(name.to_lowercase()) {
            return Err(format!("{name} is listed twice."));
        }
        if !LEVEL_KINDS.contains(&method.level_kind.as_str()) {
            return Err(format!("{name}: the level is one of {}.", LEVEL_KINDS.join(", ")));
        }
        if !SETUP_PER.contains(&method.setup_per.as_str()) {
            return Err(format!("{name}: setup is per {}.", SETUP_PER.join(" or per ")));
        }
        let fees = [
            method.setup_cost, method.setup_price, method.digitizing_cost, method.digitizing_price, method.color_change_cost,
            method.color_change_price, method.ltm_cost, method.ltm_price, method.artwork_price,
        ];
        if !money_ok(&fees) || method.minimum_qty < 0 {
            return Err(format!("{name}: fees and the minimum are zero or more."));
        }
        if !method.rush_percent.is_finite() || !(0.0..=200.0).contains(&method.rush_percent) {
            return Err(format!("{name}: rush is a percent from 0 to 200."));
        }
        let mut seen = std::collections::HashSet::new();
        for run in &method.runs {
            if run.qty_from < 1 || run.level_up_to < 0 || !money_ok(&[run.cost, run.price]) {
                return Err(format!("{name}: each run charge starts at 1 or more and costs zero or more."));
            }
            if !seen.insert((run.qty_from, run.level_up_to)) {
                return Err(format!("{name}: two run charges for {} pieces at the same level.", run.qty_from));
            }
        }
    }
    Ok(())
}

pub fn save(conn: &Connection, decorator: &Decorator, now: i64) -> Result<i64, String> {
    check(decorator)?;
    let name = decorator.name.trim();
    let id = match decorator.id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE ext_fab_decorator SET name = ?2, notes = ?3, list_date = ?4, updated_at = ?5 WHERE id = ?1",
                    params![id, name, decorator.notes.trim(), decorator.list_date.trim(), now],
                )
                .map_err(|_| format!("{name} is already a decorator."))?;
            if changed == 0 {
                return Err("That decorator is not in the list.".to_owned());
            }
            conn.execute("DELETE FROM ext_fab_deco_method WHERE decorator_id = ?1", params![id]).map_err(err)?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO ext_fab_decorator (name, notes, list_date, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![name, decorator.notes.trim(), decorator.list_date.trim(), now],
            )
            .map_err(|_| format!("{name} is already a decorator."))?;
            conn.last_insert_rowid()
        }
    };
    for method in &decorator.methods {
        let m = method;
        conn.execute(
            "INSERT INTO ext_fab_deco_method (decorator_id, name, level_kind, minimum_qty, setup_cost_cents, setup_price_cents, setup_per, \
             digitizing_cost_cents, digitizing_price_cents, color_change_cost_cents, color_change_price_cents, ltm_cost_cents, \
             ltm_price_cents, artwork_price_cents, rush_percent) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                id, m.name.trim(), m.level_kind, m.minimum_qty, cents(m.setup_cost), cents(m.setup_price), m.setup_per,
                cents(m.digitizing_cost), cents(m.digitizing_price), cents(m.color_change_cost), cents(m.color_change_price),
                cents(m.ltm_cost), cents(m.ltm_price), cents(m.artwork_price), m.rush_percent
            ],
        )
        .map_err(err)?;
        let method_id = conn.last_insert_rowid();
        for run in &m.runs {
            conn.execute(
                "INSERT INTO ext_fab_deco_run (method_id, qty_from, level_up_to, cost_cents, price_cents) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![method_id, run.qty_from, run.level_up_to, cents(run.cost), cents(run.price)],
            )
            .map_err(err)?;
        }
    }
    Ok(id)
}

fn method_from(conn: &Connection, method_id: i64) -> Result<(i64, Method), String> {
    let found = conn
        .query_row(
            "SELECT decorator_id, name, level_kind, minimum_qty, setup_cost_cents, setup_price_cents, setup_per, digitizing_cost_cents, \
             digitizing_price_cents, color_change_cost_cents, color_change_price_cents, ltm_cost_cents, ltm_price_cents, \
             artwork_price_cents, rush_percent FROM ext_fab_deco_method WHERE id = ?1",
            params![method_id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    Method {
                        id: Some(method_id),
                        name: row.get(1)?,
                        level_kind: row.get(2)?,
                        minimum_qty: row.get(3)?,
                        setup_cost: dollars(row.get(4)?),
                        setup_price: dollars(row.get(5)?),
                        setup_per: row.get(6)?,
                        digitizing_cost: dollars(row.get(7)?),
                        digitizing_price: dollars(row.get(8)?),
                        color_change_cost: dollars(row.get(9)?),
                        color_change_price: dollars(row.get(10)?),
                        ltm_cost: dollars(row.get(11)?),
                        ltm_price: dollars(row.get(12)?),
                        artwork_price: dollars(row.get(13)?),
                        rush_percent: row.get(14)?,
                        runs: Vec::new(),
                    },
                ))
            },
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That decoration method is not in the list.".to_owned())?;
    let (decorator_id, mut method) = found;
    let mut statement = conn
        .prepare("SELECT qty_from, level_up_to, cost_cents, price_cents FROM ext_fab_deco_run WHERE method_id = ?1 ORDER BY qty_from, level_up_to")
        .map_err(err)?;
    method.runs = statement
        .query_map(params![method_id], |row| {
            Ok(RunCharge { qty_from: row.get(0)?, level_up_to: row.get(1)?, cost: dollars(row.get(2)?), price: dollars(row.get(3)?) })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok((decorator_id, method))
}

pub fn get(conn: &Connection, id: i64) -> Result<Decorator, String> {
    let (name, notes, list_date): (String, String, String) = conn
        .query_row("SELECT name, notes, list_date FROM ext_fab_decorator WHERE id = ?1", params![id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That decorator is not in the list.".to_owned())?;
    let mut statement = conn.prepare("SELECT id FROM ext_fab_deco_method WHERE decorator_id = ?1 ORDER BY id").map_err(err)?;
    let ids = statement.query_map(params![id], |row| row.get::<_, i64>(0)).map_err(err)?.collect::<Result<Vec<_>, _>>().map_err(err)?;
    let methods = ids.into_iter().map(|method_id| method_from(conn, method_id).map(|(_, method)| method)).collect::<Result<Vec<_>, _>>()?;
    Ok(Decorator { id: Some(id), name, notes, list_date, methods })
}

pub fn list(conn: &Connection) -> Result<Vec<Decorator>, String> {
    let mut statement = conn.prepare("SELECT id FROM ext_fab_decorator ORDER BY name COLLATE NOCASE").map_err(err)?;
    let ids = statement.query_map([], |row| row.get::<_, i64>(0)).map_err(err)?.collect::<Result<Vec<_>, _>>().map_err(err)?;
    ids.into_iter().map(|id| get(conn, id)).collect()
}

/// The run charge for a quantity and level: the largest break at or under the quantity, and
/// within it the smallest level that covers the asked level (0 covers any).
fn run_for(runs: &[RunCharge], qty: f64, level: i64) -> Option<&RunCharge> {
    let start = runs.iter().filter(|run| run.qty_from as f64 <= qty).map(|run| run.qty_from).max().or_else(|| runs.iter().map(|run| run.qty_from).min())?;
    runs.iter()
        .filter(|run| run.qty_from == start && (run.level_up_to == 0 || run.level_up_to >= level))
        .min_by_key(|run| if run.level_up_to == 0 { i64::MAX } else { run.level_up_to })
}

fn line(label: String, kind: &str, qty: f64, cost: i64, price: i64) -> QuoteLine {
    QuoteLine { label, kind: kind.to_owned(), qty, unit_cost: dollars(cost), unit_price: dollars(price), taxable: true }
}

/// Quote lines for one decoration: a run line per location, then each fee as its own line.
pub fn quote_lines(conn: &Connection, ask: &DecorationAsk) -> Result<DecorationOut, String> {
    if !ask.qty.is_finite() || ask.qty <= 0.0 {
        return Err("Enter how many pieces get decorated.".to_owned());
    }
    if ask.locations.is_empty() {
        return Err("Add at least one location, such as Left chest.".to_owned());
    }
    if ask.color_changes < 0 {
        return Err("Color changes are zero or more.".to_owned());
    }
    let (decorator_id, method) = method_from(conn, ask.method_id)?;
    let decorator = get(conn, decorator_id)?;
    let level_word = match method.level_kind.as_str() {
        "colors" => " colors",
        "stitches_k" => "k stitches",
        _ => "",
    };
    let mut lines = Vec::new();
    let mut notes = Vec::new();
    for location in &ask.locations {
        let place = if location.name.trim().is_empty() { "Decoration" } else { location.name.trim() };
        let run = run_for(&method.runs, ask.qty, location.level)
            .ok_or_else(|| format!("{} {} has no run charge for {} pieces at level {}.", decorator.name, method.name, ask.qty, location.level))?;
        let detail = if level_word.is_empty() { String::new() } else { format!(", {}{level_word}", location.level) };
        lines.push(line(format!("{} {place}{detail}", method.name), "decoration", ask.qty, cents(run.cost), cents(run.price)));
        let setups = if method.setup_per == "color" { location.level.max(1) } else { 1 } as f64;
        if method.setup_cost > 0.0 || method.setup_price > 0.0 {
            lines.push(line(format!("Setup, {place}"), "setup", setups, cents(method.setup_cost), cents(method.setup_price)));
        }
    }
    if ask.new_digitizing && (method.digitizing_cost > 0.0 || method.digitizing_price > 0.0) {
        lines.push(line("Digitizing".to_owned(), "fee", 1.0, cents(method.digitizing_cost), cents(method.digitizing_price)));
    }
    if ask.color_changes > 0 {
        lines.push(line(
            "Color change".to_owned(),
            "fee",
            ask.color_changes as f64,
            cents(method.color_change_cost),
            cents(method.color_change_price),
        ));
    }
    let under_minimum = method.minimum_qty > 0 && ask.qty < method.minimum_qty as f64;
    if under_minimum {
        lines.push(line("Less than minimum".to_owned(), "fee", 1.0, cents(method.ltm_cost), cents(method.ltm_price)));
        notes.push(format!("Under the {} minimum of {} pieces. The less-than-minimum fee is on its own line.", decorator.name, method.minimum_qty));
    }
    if ask.artwork {
        lines.push(line("Artwork".to_owned(), "fee", 1.0, 0, cents(method.artwork_price)));
    }
    if ask.rush && method.rush_percent > 0.0 {
        let (cost, price) = lines.iter().fold((0i64, 0i64), |(cost, price), item| {
            (cost + (cents(item.unit_cost) as f64 * item.qty).round() as i64, price + (cents(item.unit_price) as f64 * item.qty).round() as i64)
        });
        let share = method.rush_percent / 100.0;
        lines.push(line(
            format!("Rush, {}%", method.rush_percent),
            "fee",
            1.0,
            (cost as f64 * share).round() as i64,
            (price as f64 * share).round() as i64,
        ));
    }
    if !decorator.list_date.trim().is_empty() {
        notes.push(format!("Prices from the {} list dated {}.", decorator.name, decorator.list_date.trim()));
    }
    if lines.iter().any(|item| item.unit_price == 0.0) {
        notes.push("A line has no price yet. Set it before saving.".to_owned());
    }
    Ok(DecorationOut { lines, notes, under_minimum })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> rusqlite::Connection {
        crate::money::test_db()
    }

    fn embroiderer() -> Decorator {
        Decorator {
            name: "SYNTHETIC Stitch Co".to_owned(),
            list_date: "2026-01-01".to_owned(),
            methods: vec![Method {
                name: "Embroidery".to_owned(),
                level_kind: "stitches_k".to_owned(),
                minimum_qty: 12,
                setup_per: "location".to_owned(),
                digitizing_cost: 40.0,
                digitizing_price: 60.0,
                color_change_cost: 5.0,
                color_change_price: 10.0,
                ltm_cost: 25.0,
                ltm_price: 40.0,
                artwork_price: 100.0,
                rush_percent: 25.0,
                runs: vec![
                    RunCharge { qty_from: 1, level_up_to: 5, cost: 5.0, price: 8.0 },
                    RunCharge { qty_from: 1, level_up_to: 10, cost: 6.0, price: 9.5 },
                    RunCharge { qty_from: 48, level_up_to: 5, cost: 4.0, price: 6.5 },
                    RunCharge { qty_from: 48, level_up_to: 10, cost: 4.75, price: 7.5 },
                ],
                ..Method::default()
            }],
            ..Decorator::default()
        }
    }

    fn printer() -> Decorator {
        Decorator {
            name: "SYNTHETIC Print Shop".to_owned(),
            methods: vec![Method {
                name: "Screen print".to_owned(),
                level_kind: "colors".to_owned(),
                minimum_qty: 24,
                setup_cost: 20.0,
                setup_price: 30.0,
                setup_per: "color".to_owned(),
                runs: vec![RunCharge { qty_from: 24, level_up_to: 0, cost: 1.5, price: 2.5 }],
                ..Method::default()
            }],
            ..Decorator::default()
        }
    }

    fn method_id(conn: &rusqlite::Connection, decorator: i64) -> i64 {
        get(&conn, decorator).unwrap().methods[0].id.unwrap()
    }

    #[test]
    fn a_price_list_is_saved_and_bad_rows_are_refused() {
        let conn = db();
        let id = save(&conn, &embroiderer(), 1).unwrap();
        let back = get(&conn, id).unwrap();
        assert_eq!(back.methods[0].runs.len(), 4);
        assert_eq!(back.methods[0].digitizing_price, 60.0);
        let mut bad = embroiderer();
        bad.methods[0].runs.push(RunCharge { qty_from: 1, level_up_to: 5, cost: 1.0, price: 1.0 });
        assert!(save(&conn, &bad, 1).is_err(), "two run charges at one break and level");
        let mut bad = embroiderer();
        bad.methods[0].level_kind = "inches".to_owned();
        assert!(save(&conn, &bad, 1).is_err());
        assert!(save(&conn, &embroiderer(), 2).is_err(), "names are unique");
    }

    #[test]
    fn embroidery_picks_the_break_and_the_stitch_level_and_lists_every_fee() {
        let conn = db();
        let id = save(&conn, &embroiderer(), 1).unwrap();
        let method = method_id(&conn, id);
        let ask = DecorationAsk {
            method_id: method,
            qty: 48.0,
            locations: vec![Location { name: "Left chest".to_owned(), level: 8 }],
            new_digitizing: true,
            color_changes: 1,
            artwork: false,
            rush: false,
        };
        let out = quote_lines(&conn, &ask).unwrap();
        assert_eq!(out.lines[0].label, "Embroidery Left chest, 8k stitches");
        assert_eq!((out.lines[0].unit_cost, out.lines[0].unit_price), (4.75, 7.5), "48 pieces, up to 10k stitches");
        assert_eq!(out.lines.iter().map(|item| item.label.as_str()).collect::<Vec<_>>(), vec!["Embroidery Left chest, 8k stitches", "Digitizing", "Color change"]);
        assert!(!out.under_minimum);
        assert!(out.notes.iter().any(|note| note.contains("dated 2026-01-01")));
    }

    #[test]
    fn under_the_minimum_adds_its_fee_and_rush_is_a_share_of_the_rest() {
        let conn = db();
        let id = save(&conn, &embroiderer(), 1).unwrap();
        let ask = DecorationAsk {
            method_id: method_id(&conn, id),
            qty: 6.0,
            locations: vec![Location { name: "Left chest".to_owned(), level: 4 }],
            rush: true,
            artwork: true,
            ..DecorationAsk::default()
        };
        let out = quote_lines(&conn, &ask).unwrap();
        assert!(out.under_minimum);
        let labels: Vec<&str> = out.lines.iter().map(|item| item.label.as_str()).collect();
        assert_eq!(labels, vec!["Embroidery Left chest, 4k stitches", "Less than minimum", "Artwork", "Rush, 25%"]);
        let rush = out.lines.last().unwrap();
        assert_eq!(rush.unit_cost, (6.0 * 5.0 + 25.0) * 0.25, "a quarter of the cost before rush");
        assert_eq!(rush.unit_price, (6.0 * 8.0 + 40.0 + 100.0) * 0.25);
        let too_big = DecorationAsk { locations: vec![Location { name: "Back".to_owned(), level: 30 }], ..ask };
        assert!(quote_lines(&conn, &too_big).is_err(), "no run charge covers 30k stitches");
    }

    #[test]
    fn screen_print_charges_setup_per_color_for_each_location() {
        let conn = db();
        let id = save(&conn, &printer(), 1).unwrap();
        let ask = DecorationAsk {
            method_id: method_id(&conn, id),
            qty: 100.0,
            locations: vec![Location { name: "Front".to_owned(), level: 3 }, Location { name: "Back".to_owned(), level: 1 }],
            ..DecorationAsk::default()
        };
        let out = quote_lines(&conn, &ask).unwrap();
        let setups: Vec<(String, f64)> = out.lines.iter().filter(|item| item.kind == "setup").map(|item| (item.label.clone(), item.qty)).collect();
        assert_eq!(setups, vec![("Setup, Front".to_owned(), 3.0), ("Setup, Back".to_owned(), 1.0)]);
        assert_eq!(out.lines[0].unit_price, 2.5, "a level of 0 covers any number of colors");
    }
}

// Client commands (extension contract section 4).
pub const PART: &str = "ext.decoration";
pub const PAGE: &str = "ext.decoration.board";
pub const MIGRATION: &str = include_str!("../migrations/003_decoration.sql");

use crate::cmd::{arg, out, Ctx};
use serde_json::Value;

pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    out(list(ctx.conn)?)
}

pub fn run_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let decorator: Decorator = arg(input, "decorator")?;
    let id = save(ctx.conn, &decorator, ctx.now)?;
    ctx.audit("ext.decoration.save", &format!("decorator:{id}"), "saved")?;
    out(get(ctx.conn, id)?)
}

pub fn run_lines(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let ask: DecorationAsk = arg(input, "ask")?;
    out(quote_lines(ctx.conn, &ask)?)
}
