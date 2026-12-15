//! Presentations: products picked for one customer, with what the customer may see and the price
//! chosen for them. Not a quote. The copy carries no supplier, item number, cost or margin.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::hub::{ExtBusiness, ExtContact, HubReads};
use crate::money::{cents, dollars};
use crate::products::{self, CustomerSafe};

pub const PART: &str = "ext.presentations";
pub const PAGE: &str = "ext.presentations.board";
pub const MIGRATION: &str = include_str!("../migrations/004_presentations.sql");

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PresentationItem {
    pub product_id: i64,
    /// The quantity the price is for. 0: no quantity shown.
    pub qty: i64,
    /// Dollars per piece the customer sees. 0: no price shown.
    pub price: f64,
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Presentation {
    pub id: Option<i64>,
    pub contact_id: i64,
    pub business_id: Option<i64>,
    pub title: String,
    pub notes: String,
    pub items: Vec<PresentationItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationRow {
    pub id: i64,
    pub number: String,
    pub title: String,
    pub customer: String,
    pub items: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownItem {
    pub product: CustomerSafe,
    pub qty: i64,
    pub price: f64,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationCopy {
    pub number: String,
    pub title: String,
    pub created_at: i64,
    pub business: Option<ExtBusiness>,
    pub customer: ExtContact,
    pub notes: String,
    pub items: Vec<ShownItem>,
}

pub fn save(conn: &Connection, hub: &dyn HubReads, presentation: &Presentation, who: &str, now: i64) -> Result<i64, String> {
    hub.contact(presentation.contact_id).map_err(|_| "Pick a customer for the presentation.".to_owned())?;
    if presentation.items.is_empty() {
        return Err("Add at least one product.".to_owned());
    }
    for item in &presentation.items {
        products::get(conn, item.product_id)?;
        if item.qty < 0 || !item.price.is_finite() || item.price < 0.0 {
            return Err("Quantities and prices are zero or more.".to_owned());
        }
    }
    if presentation.business_id.is_some() && hub.business(presentation.business_id)?.is_none() {
        return Err("That business is not set up here.".to_owned());
    }
    let p = presentation;
    let id = match p.id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE ext_fab_presentation SET contact_id = ?2, business_id = ?3, title = ?4, notes = ?5, updated_at = ?6 WHERE id = ?1",
                    params![id, p.contact_id, p.business_id, p.title.trim(), p.notes.trim(), now],
                )
                .map_err(err)?;
            if changed == 0 {
                return Err("That presentation is not in the list.".to_owned());
            }
            conn.execute("DELETE FROM ext_fab_presentation_item WHERE presentation_id = ?1", params![id]).map_err(err)?;
            id
        }
        None => {
            let next: i64 = conn.query_row("SELECT COALESCE(MAX(id), 0) + 1 FROM ext_fab_presentation", [], |row| row.get(0)).map_err(err)?;
            conn.execute(
                "INSERT INTO ext_fab_presentation (number, contact_id, business_id, title, notes, created_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![format!("P-{next:04}"), p.contact_id, p.business_id, p.title.trim(), p.notes.trim(), who, now],
            )
            .map_err(err)?;
            conn.last_insert_rowid()
        }
    };
    for (position, item) in p.items.iter().enumerate() {
        conn.execute(
            "INSERT INTO ext_fab_presentation_item (presentation_id, position, product_id, qty, price_cents, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, position as i64, item.product_id, item.qty, cents(item.price), item.note.trim()],
        )
        .map_err(err)?;
    }
    Ok(id)
}

pub fn get(conn: &Connection, id: i64) -> Result<Presentation, String> {
    let (contact_id, business_id, title, notes): (i64, Option<i64>, String, String) = conn
        .query_row("SELECT contact_id, business_id, title, notes FROM ext_fab_presentation WHERE id = ?1", params![id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That presentation is not in the list.".to_owned())?;
    let mut statement = conn
        .prepare("SELECT product_id, qty, price_cents, note FROM ext_fab_presentation_item WHERE presentation_id = ?1 ORDER BY position")
        .map_err(err)?;
    let items = statement
        .query_map(params![id], |row| Ok(PresentationItem { product_id: row.get(0)?, qty: row.get(1)?, price: dollars(row.get(2)?), note: row.get(3)? }))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(Presentation { id: Some(id), contact_id, business_id, title, notes, items })
}

pub fn copy(conn: &Connection, hub: &dyn HubReads, id: i64) -> Result<PresentationCopy, String> {
    let stored = get(conn, id)?;
    let (number, created_at): (String, i64) = conn
        .query_row("SELECT number, created_at FROM ext_fab_presentation WHERE id = ?1", params![id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(err)?;
    let items = stored
        .items
        .iter()
        .map(|item| Ok(ShownItem { product: products::customer_safe(&products::get(conn, item.product_id)?), qty: item.qty, price: item.price, note: item.note.clone() }))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(PresentationCopy {
        number,
        title: stored.title,
        created_at,
        business: hub.business(stored.business_id)?,
        customer: hub.contact(stored.contact_id)?,
        notes: stored.notes,
        items,
    })
}

pub fn list(conn: &Connection, hub: &dyn HubReads) -> Result<Vec<PresentationRow>, String> {
    let mut statement = conn
        .prepare(
            "SELECT p.id, p.number, p.title, p.contact_id, (SELECT COUNT(*) FROM ext_fab_presentation_item i WHERE i.presentation_id = p.id), p.updated_at \
             FROM ext_fab_presentation p ORDER BY p.updated_at DESC, p.id DESC",
        )
        .map_err(err)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, i64>(3)?, row.get::<_, i64>(4)?, row.get::<_, i64>(5)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.into_iter()
        .map(|(id, number, title, contact, items, updated_at)| {
            let customer = hub.contact(contact).map(|c| if c.company.is_empty() { c.name } else { c.company }).unwrap_or_default();
            Ok(PresentationRow { id, number, title, customer, items, updated_at })
        })
        .collect()
}

// Client commands (extension contract section 4).
use crate::cmd::{arg, out, Ctx};
use serde_json::{json, Value};

fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.id.clone()).unwrap_or_else(|| "owner".to_owned())
}

/// Presentations, with the customers, products and businesses to pick from.
pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    let contacts: Vec<Value> = ctx.contacts(None)?.into_iter().map(|c| json!({ "id": c.id, "name": c.name, "company": c.company })).collect();
    let products: Vec<Value> = products::list(ctx.conn, None)?.into_iter().map(|p| json!({ "id": p.id, "name": p.name })).collect();
    let businesses: Vec<Value> = ctx.businesses()?.into_iter().map(|b| json!({ "id": b.id, "name": b.name })).collect();
    Ok(json!({ "presentations": list(ctx.conn, ctx)?, "contacts": contacts, "products": products, "businesses": businesses }))
}

pub fn run_get(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(get(ctx.conn, arg(input, "id")?)?)
}

pub fn run_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let presentation: Presentation = arg(input, "presentation")?;
    let id = save(ctx.conn, ctx, &presentation, &who(ctx), ctx.now)?;
    ctx.audit("ext.presentations.save", &format!("presentation:{id}"), "saved")?;
    out(get(ctx.conn, id)?)
}

pub fn run_copy(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(copy(ctx.conn, ctx, arg(input, "id")?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::FakeHub;
    use crate::products::{PriceBreak, Product};

    fn product(conn: &Connection) -> i64 {
        let item = Product {
            name: "SYNTHETIC tumbler".to_owned(),
            supplier: "SYNTHETIC Supplier".to_owned(),
            supplier_item: "SYN-77".to_owned(),
            description: "Holds 20 oz.".to_owned(),
            breaks: vec![PriceBreak { qty_from: 48, net: 6.5, retail: 12.0 }],
            ..Product::default()
        };
        products::save(conn, &item, 1).unwrap()
    }

    #[test]
    fn a_presentation_is_numbered_and_its_copy_has_no_supplier_or_cost() {
        let conn = crate::money::test_db();
        let hub = FakeHub::default();
        let product_id = product(&conn);
        let mut p = Presentation { contact_id: 1, business_id: Some(1), title: "SYNTHETIC gala ideas".to_owned(), items: vec![PresentationItem { product_id, qty: 48, price: 11.0, note: String::new() }], ..Presentation::default() };
        assert!(save(&conn, &hub, &Presentation { contact_id: 9, ..p.clone() }, "staff", 1).is_err(), "unknown customer");
        assert!(save(&conn, &hub, &Presentation { business_id: Some(5), ..p.clone() }, "staff", 1).is_err(), "unknown business");
        assert!(save(&conn, &hub, &Presentation { items: vec![], ..p.clone() }, "staff", 1).is_err(), "no products");
        let id = save(&conn, &hub, &p, "staff", 1).unwrap();
        let shown = copy(&conn, &hub, id).unwrap();
        assert_eq!(shown.number, "P-0001");
        assert_eq!(shown.business.unwrap().name, "SYNTHETIC Merch");
        let text = serde_json::to_string(&shown.items).unwrap();
        assert!(!text.contains("SYNTHETIC Supplier") && !text.contains("SYN-77") && !text.contains("6.5"));
        p.id = Some(id);
        p.title = "SYNTHETIC gala ideas, second look".to_owned();
        assert_eq!(save(&conn, &hub, &p, "staff", 2).unwrap(), id);
        let rows = list(&conn, &hub).unwrap();
        assert_eq!((rows.len(), rows[0].customer.as_str(), rows[0].items), (1, "SYNTHETIC Tap", 1));
    }
}
