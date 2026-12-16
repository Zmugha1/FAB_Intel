//! Products (R33d). What a distributor sells: the supplier's price breaks by quantity and the
//! minimum, what a customer may see about the product, apparel sizes with their upcharges and
//! colors, and collections sold at one price. A product turns into quote lines here, in code,
//! in cents: the break is chosen by the total quantity, sizes add their upcharge, and a quantity
//! under the minimum is named on the quote, never hidden.
//!
//! The supplier, the supplier's item number and the cost are internal. A document a customer
//! sees leaves them out (the quote and presentation steps read `customer_safe`).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::money::{cents, dollars, Line as QuoteLine};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PriceBreak {
    pub qty_from: i64,
    /// Dollars, the supplier's net cost per unit.
    pub net: f64,
    /// Dollars, the list or retail price per unit. Zero when unknown.
    pub retail: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SizeOption {
    pub size: String,
    /// Dollars added to the unit cost for this size, such as a 2XL upcharge.
    pub upcharge_cost: f64,
    /// Dollars added to the unit price for this size.
    pub upcharge_price: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Product {
    pub id: Option<i64>,
    pub name: String,
    pub category: String,
    pub supplier: String,
    pub supplier_item: String,
    pub description: String,
    pub imprint: String,
    pub production_days: Option<i64>,
    pub ships_from: String,
    pub made_in_usa: bool,
    pub safety: String,
    pub minimum_qty: i64,
    pub closeout: bool,
    pub notes: String,
    pub breaks: Vec<PriceBreak>,
    pub sizes: Vec<SizeOption>,
    pub colors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductRow {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub supplier: String,
    pub minimum_qty: i64,
    /// Dollars, the lowest net cost over all breaks.
    pub from_net: Option<f64>,
    pub closeout: bool,
    pub apparel: bool,
}

/// What a customer may see about a product. No supplier, item number or cost.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerSafe {
    pub name: String,
    pub category: String,
    pub description: String,
    pub imprint: String,
    pub production_days: Option<i64>,
    pub ships_from: String,
    pub made_in_usa: bool,
    pub safety: String,
    pub sizes: Vec<String>,
    pub colors: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GridCell {
    pub size: String,
    pub color: String,
    pub qty: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinesOut {
    pub lines: Vec<QuoteLine>,
    /// Plain words the person sees before adding the lines: the break used, under minimum.
    pub notes: Vec<String>,
    pub under_minimum: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CollectionItem {
    pub product_id: i64,
    pub qty: i64,
    #[serde(skip_deserializing)]
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Collection {
    pub id: Option<i64>,
    pub name: String,
    /// Dollars, the price the set sells for.
    pub price: f64,
    pub notes: String,
    pub items: Vec<CollectionItem>,
    /// Dollars, worked out: each item's net cost at its quantity.
    #[serde(skip_deserializing)]
    pub cost: f64,
    /// Gross profit over price. None when the price is zero.
    #[serde(skip_deserializing)]
    pub margin: Option<f64>,
}

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

fn check(product: &Product) -> Result<(), String> {
    if product.name.trim().is_empty() {
        return Err("A product needs a name.".to_owned());
    }
    if product.minimum_qty < 0 {
        return Err("A minimum is zero or more.".to_owned());
    }
    let mut seen = std::collections::HashSet::new();
    for item in &product.breaks {
        if item.qty_from < 1 {
            return Err("A price break starts at a quantity of 1 or more.".to_owned());
        }
        if !item.net.is_finite() || item.net < 0.0 || !item.retail.is_finite() || item.retail < 0.0 {
            return Err("Costs and prices are zero or more dollars.".to_owned());
        }
        if !seen.insert(item.qty_from) {
            return Err(format!("Two price breaks start at {}.", item.qty_from));
        }
    }
    for size in &product.sizes {
        if size.size.trim().is_empty() {
            return Err("A size needs a name, such as S or 2XL.".to_owned());
        }
        if !size.upcharge_cost.is_finite() || size.upcharge_cost < 0.0 || !size.upcharge_price.is_finite() || size.upcharge_price < 0.0 {
            return Err("An upcharge is zero or more dollars.".to_owned());
        }
    }
    Ok(())
}

/// Adds or updates a product with its breaks, sizes and colors. The breaks are kept in
/// quantity order.
pub fn save(conn: &Connection, product: &Product, now: i64) -> Result<i64, String> {
    check(product)?;
    let p = product;
    let id = match p.id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE ext_fab_product SET name = ?2, category = ?3, supplier = ?4, supplier_item = ?5, description = ?6, imprint = ?7, \
                     production_days = ?8, ships_from = ?9, made_in_usa = ?10, safety = ?11, minimum_qty = ?12, closeout = ?13, \
                     notes = ?14, updated_at = ?15 WHERE id = ?1",
                    params![
                        id, p.name.trim(), p.category.trim(), p.supplier.trim(), p.supplier_item.trim(), p.description.trim(),
                        p.imprint.trim(), p.production_days, p.ships_from.trim(), p.made_in_usa, p.safety.trim(), p.minimum_qty,
                        p.closeout, p.notes.trim(), now
                    ],
                )
                .map_err(err)?;
            if changed == 0 {
                return Err("That product is not in the list.".to_owned());
            }
            for table in ["ext_fab_product_break", "ext_fab_product_size", "ext_fab_product_color"] {
                conn.execute(&format!("DELETE FROM {table} WHERE product_id = ?1"), params![id]).map_err(err)?;
            }
            id
        }
        None => {
            conn.execute(
                "INSERT INTO ext_fab_product (name, category, supplier, supplier_item, description, imprint, production_days, ships_from, \
                 made_in_usa, safety, minimum_qty, closeout, notes, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
                params![
                    p.name.trim(), p.category.trim(), p.supplier.trim(), p.supplier_item.trim(), p.description.trim(), p.imprint.trim(),
                    p.production_days, p.ships_from.trim(), p.made_in_usa, p.safety.trim(), p.minimum_qty, p.closeout, p.notes.trim(), now
                ],
            )
            .map_err(err)?;
            conn.last_insert_rowid()
        }
    };
    let mut breaks = p.breaks.clone();
    breaks.sort_by_key(|item| item.qty_from);
    for item in &breaks {
        conn.execute(
            "INSERT INTO ext_fab_product_break (product_id, qty_from, net_cents, retail_cents) VALUES (?1, ?2, ?3, ?4)",
            params![id, item.qty_from, cents(item.net), cents(item.retail)],
        )
        .map_err(err)?;
    }
    for (position, size) in p.sizes.iter().enumerate() {
        conn.execute(
            "INSERT INTO ext_fab_product_size (product_id, position, size, upcharge_cost_cents, upcharge_price_cents) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, position as i64, size.size.trim(), cents(size.upcharge_cost), cents(size.upcharge_price)],
        )
        .map_err(err)?;
    }
    for (position, color) in p.colors.iter().map(|color| color.trim()).filter(|color| !color.is_empty()).enumerate() {
        conn.execute("INSERT INTO ext_fab_product_color (product_id, position, color) VALUES (?1, ?2, ?3)", params![id, position as i64, color])
            .map_err(err)?;
    }
    Ok(id)
}

pub fn get(conn: &Connection, id: i64) -> Result<Product, String> {
    let mut product = conn
        .query_row(
            "SELECT name, category, supplier, supplier_item, description, imprint, production_days, ships_from, made_in_usa, safety, \
             minimum_qty, closeout, notes FROM ext_fab_product WHERE id = ?1",
            params![id],
            |row| {
                Ok(Product {
                    id: Some(id),
                    name: row.get(0)?,
                    category: row.get(1)?,
                    supplier: row.get(2)?,
                    supplier_item: row.get(3)?,
                    description: row.get(4)?,
                    imprint: row.get(5)?,
                    production_days: row.get(6)?,
                    ships_from: row.get(7)?,
                    made_in_usa: row.get(8)?,
                    safety: row.get(9)?,
                    minimum_qty: row.get(10)?,
                    closeout: row.get(11)?,
                    notes: row.get(12)?,
                    ..Product::default()
                })
            },
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That product is not in the list.".to_owned())?;
    let mut statement = conn
        .prepare("SELECT qty_from, net_cents, retail_cents FROM ext_fab_product_break WHERE product_id = ?1 ORDER BY qty_from")
        .map_err(err)?;
    product.breaks = statement
        .query_map(params![id], |row| {
            Ok(PriceBreak { qty_from: row.get(0)?, net: dollars(row.get(1)?), retail: dollars(row.get(2)?) })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let mut statement = conn
        .prepare("SELECT size, upcharge_cost_cents, upcharge_price_cents FROM ext_fab_product_size WHERE product_id = ?1 ORDER BY position")
        .map_err(err)?;
    product.sizes = statement
        .query_map(params![id], |row| {
            Ok(SizeOption { size: row.get(0)?, upcharge_cost: dollars(row.get(1)?), upcharge_price: dollars(row.get(2)?) })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let mut statement = conn.prepare("SELECT color FROM ext_fab_product_color WHERE product_id = ?1 ORDER BY position").map_err(err)?;
    product.colors = statement
        .query_map(params![id], |row| row.get(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(product)
}

pub fn list(conn: &Connection, search: Option<&str>) -> Result<Vec<ProductRow>, String> {
    let mut statement = conn
        .prepare(
            "SELECT p.id, p.name, p.category, p.supplier, p.minimum_qty, \
             (SELECT MIN(net_cents) FROM ext_fab_product_break b WHERE b.product_id = p.id), p.closeout, \
             (SELECT COUNT(*) FROM ext_fab_product_size s WHERE s.product_id = p.id) \
             FROM ext_fab_product p WHERE p.active = 1 ORDER BY p.name COLLATE NOCASE, p.id",
        )
        .map_err(err)?;
    let rows = statement
        .query_map([], |row| {
            Ok(ProductRow {
                id: row.get(0)?,
                name: row.get(1)?,
                category: row.get(2)?,
                supplier: row.get(3)?,
                minimum_qty: row.get(4)?,
                from_net: row.get::<_, Option<i64>>(5)?.map(dollars),
                closeout: row.get(6)?,
                apparel: row.get::<_, i64>(7)? > 0,
            })
        })
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let needle = search.map(|text| text.trim().to_lowercase()).filter(|text| !text.is_empty());
    Ok(rows
        .into_iter()
        .filter(|row| {
            needle.as_ref().is_none_or(|needle| {
                format!("{} {} {}", row.name, row.category, row.supplier).to_lowercase().contains(needle.as_str())
            })
        })
        .collect())
}

pub fn customer_safe(product: &Product) -> CustomerSafe {
    CustomerSafe {
        name: product.name.clone(),
        category: product.category.clone(),
        description: product.description.clone(),
        imprint: product.imprint.clone(),
        production_days: product.production_days,
        ships_from: product.ships_from.clone(),
        made_in_usa: product.made_in_usa,
        safety: product.safety.clone(),
        sizes: product.sizes.iter().map(|size| size.size.clone()).collect(),
        colors: product.colors.clone(),
    }
}

/// The break a total quantity falls in: the largest start at or under it, else the lowest.
fn break_for(breaks: &[PriceBreak], total: f64) -> Option<&PriceBreak> {
    let mut sorted: Vec<&PriceBreak> = breaks.iter().collect();
    sorted.sort_by_key(|item| item.qty_from);
    sorted.iter().rev().find(|item| item.qty_from as f64 <= total).or_else(|| sorted.first()).copied()
}

/// Quote lines for a product. One line per size and color with a quantity; a product with no
/// sizes takes one row with an empty size. The break comes from the total quantity. The price
/// is the break's retail price when it has one, else the cost, for the person to set.
pub fn quote_lines(product: &Product, grid: &[GridCell]) -> Result<LinesOut, String> {
    let rows: Vec<&GridCell> = grid.iter().filter(|cell| cell.qty > 0.0).collect();
    if rows.is_empty() {
        return Err("Enter a quantity first.".to_owned());
    }
    if rows.iter().any(|cell| !cell.qty.is_finite()) {
        return Err("A quantity is a number.".to_owned());
    }
    let total: f64 = rows.iter().map(|cell| cell.qty).sum();
    let chosen = break_for(&product.breaks, total).ok_or("This product has no price breaks yet. Add the supplier's prices first.")?;
    let mut notes = vec![format!("Total {total} at the {}+ price break.", chosen.qty_from)];
    let minimum = product.minimum_qty.max(product.breaks.iter().map(|item| item.qty_from).min().unwrap_or(0));
    let under_minimum = minimum > 0 && total < minimum as f64;
    if under_minimum {
        notes.push(format!("Under the supplier minimum of {minimum}. Ask for a less-than-minimum charge or change the quantity."));
    }
    if chosen.retail == 0.0 {
        notes.push("No retail price on file. The price starts at cost; set it before saving.".to_owned());
    }
    let mut lines = Vec::new();
    for cell in rows {
        let size = product.sizes.iter().find(|option| option.size == cell.size);
        if !cell.size.is_empty() && size.is_none() {
            return Err(format!("{} is not a size of this product.", cell.size));
        }
        if !cell.color.is_empty() && !product.colors.iter().any(|color| color == &cell.color) {
            return Err(format!("{} is not a color of this product.", cell.color));
        }
        let up_cost = size.map_or(0, |option| cents(option.upcharge_cost));
        let up_price = size.map_or(0, |option| cents(option.upcharge_price));
        let base_price = if chosen.retail > 0.0 { cents(chosen.retail) } else { cents(chosen.net) };
        let label = [product.name.as_str(), cell.color.as_str(), cell.size.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(QuoteLine {
            label,
            kind: "product".to_owned(),
            qty: cell.qty,
            unit_cost: dollars(cents(chosen.net) + up_cost),
            unit_price: dollars(base_price + up_price),
            taxable: true,
        });
    }
    Ok(LinesOut { lines, notes, under_minimum })
}

fn collection_cost(conn: &Connection, items: &[CollectionItem]) -> Result<(i64, Vec<String>), String> {
    let mut total = 0;
    let mut missing = Vec::new();
    for item in items {
        let product = get(conn, item.product_id)?;
        match break_for(&product.breaks, item.qty as f64) {
            Some(chosen) => total += cents(chosen.net) * item.qty,
            None => missing.push(product.name),
        }
    }
    Ok((total, missing))
}

pub fn save_collection(conn: &Connection, collection: &Collection, now: i64) -> Result<i64, String> {
    let name = collection.name.trim();
    if name.is_empty() {
        return Err("A collection needs a name.".to_owned());
    }
    if !collection.price.is_finite() || collection.price < 0.0 {
        return Err("A price is zero or more dollars.".to_owned());
    }
    if collection.items.is_empty() || collection.items.iter().any(|item| item.qty < 1) {
        return Err("A collection holds at least one product, each with a quantity of 1 or more.".to_owned());
    }
    for item in &collection.items {
        get(conn, item.product_id)?;
    }
    let id = match collection.id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE ext_fab_collection SET name = ?2, price_cents = ?3, notes = ?4, updated_at = ?5 WHERE id = ?1",
                    params![id, name, cents(collection.price), collection.notes.trim(), now],
                )
                .map_err(|_| format!("{name} is already a collection."))?;
            if changed == 0 {
                return Err("That collection is not in the list.".to_owned());
            }
            conn.execute("DELETE FROM ext_fab_collection_item WHERE collection_id = ?1", params![id]).map_err(err)?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO ext_fab_collection (name, price_cents, notes, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![name, cents(collection.price), collection.notes.trim(), now],
            )
            .map_err(|_| format!("{name} is already a collection."))?;
            conn.last_insert_rowid()
        }
    };
    for item in &collection.items {
        conn.execute("INSERT INTO ext_fab_collection_item (collection_id, product_id, qty) VALUES (?1, ?2, ?3)", params![id, item.product_id, item.qty])
            .map_err(err)?;
    }
    Ok(id)
}

pub fn get_collection(conn: &Connection, id: i64) -> Result<Collection, String> {
    let (name, price, notes): (String, i64, String) = conn
        .query_row("SELECT name, price_cents, notes FROM ext_fab_collection WHERE id = ?1", params![id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That collection is not in the list.".to_owned())?;
    let mut statement = conn
        .prepare("SELECT i.product_id, i.qty, p.name FROM ext_fab_collection_item i JOIN ext_fab_product p ON p.id = i.product_id WHERE i.collection_id = ?1 ORDER BY i.id")
        .map_err(err)?;
    let items = statement
        .query_map(params![id], |row| Ok(CollectionItem { product_id: row.get(0)?, qty: row.get(1)?, name: row.get(2)? }))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let (cost, _) = collection_cost(conn, &items)?;
    let margin = if price > 0 { Some((price - cost) as f64 / price as f64) } else { None };
    Ok(Collection { id: Some(id), name, price: dollars(price), notes, items, cost: dollars(cost), margin })
}

pub fn collections(conn: &Connection) -> Result<Vec<Collection>, String> {
    let mut statement = conn.prepare("SELECT id FROM ext_fab_collection ORDER BY name COLLATE NOCASE").map_err(err)?;
    let ids = statement.query_map([], |row| row.get::<_, i64>(0)).map_err(err)?.collect::<Result<Vec<_>, _>>().map_err(err)?;
    ids.into_iter().map(|id| get_collection(conn, id)).collect()
}

/// One quote line for a collection: the set's cost and price, times how many sets.
pub fn collection_line(conn: &Connection, id: i64, sets: f64) -> Result<LinesOut, String> {
    if !sets.is_finite() || sets <= 0.0 {
        return Err("Enter how many sets.".to_owned());
    }
    let collection = get_collection(conn, id)?;
    let (cost, missing) = collection_cost(conn, &collection.items)?;
    let mut notes = vec![format!(
        "{} sets of {}.",
        sets,
        collection.items.iter().map(|item| format!("{} x {}", item.qty, item.name)).collect::<Vec<_>>().join(", ")
    )];
    if !missing.is_empty() {
        notes.push(format!("No price breaks yet for {}. The cost is short until they are added.", missing.join(", ")));
    }
    Ok(LinesOut {
        lines: vec![QuoteLine {
            label: collection.name,
            kind: "collection".to_owned(),
            qty: sets,
            unit_cost: dollars(cost),
            unit_price: collection.price,
            taxable: true,
        }],
        notes,
        under_minimum: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> rusqlite::Connection {
        crate::money::test_db()
    }

    fn coaster() -> Product {
        Product {
            name: "SYNTHETIC coaster 60 pt".to_owned(),
            category: "Coasters".to_owned(),
            supplier: "SYNTHETIC Supplier".to_owned(),
            supplier_item: "SYN-123".to_owned(),
            minimum_qty: 1200,
            breaks: vec![
                PriceBreak { qty_from: 2500, net: 0.25, retail: 0.40 },
                PriceBreak { qty_from: 1200, net: 0.30, retail: 0.45 },
            ],
            ..Product::default()
        }
    }

    fn polo() -> Product {
        Product {
            name: "SYNTHETIC polo".to_owned(),
            breaks: vec![PriceBreak { qty_from: 12, net: 14.0, retail: 0.0 }, PriceBreak { qty_from: 48, net: 12.5, retail: 0.0 }],
            sizes: vec![
                SizeOption { size: "M".to_owned(), ..SizeOption::default() },
                SizeOption { size: "2XL".to_owned(), upcharge_cost: 2.0, upcharge_price: 3.0 },
            ],
            colors: vec!["Navy".to_owned()],
            ..Product::default()
        }
    }

    #[test]
    fn a_product_is_saved_with_its_breaks_in_order_and_read_back() {
        let conn = db();
        let id = save(&conn, &coaster(), 1).unwrap();
        let back = get(&conn, id).unwrap();
        assert_eq!(back.breaks.iter().map(|item| item.qty_from).collect::<Vec<_>>(), vec![1200, 2500]);
        assert_eq!(back.breaks[0].net, 0.30);
        let rows = list(&conn, Some("coaster")).unwrap();
        assert_eq!((rows[0].from_net, rows[0].apparel), (Some(0.25), false));
        assert!(list(&conn, Some("mug")).unwrap().is_empty());
        let mut bad = coaster();
        bad.breaks.push(PriceBreak { qty_from: 1200, net: 0.2, retail: 0.0 });
        assert!(save(&conn, &bad, 1).is_err(), "two breaks at one quantity");
    }

    #[test]
    fn the_break_follows_the_total_and_under_the_minimum_is_named() {
        let product = coaster();
        let at = |qty: f64| quote_lines(&product, &[GridCell { qty, ..GridCell::default() }]).unwrap();
        let big = at(5000.0);
        assert_eq!((big.lines[0].unit_cost, big.lines[0].unit_price, big.under_minimum), (0.25, 0.40, false));
        let mid = at(1200.0);
        assert_eq!(mid.lines[0].unit_cost, 0.30);
        let small = at(250.0);
        assert!(small.under_minimum);
        assert_eq!(small.lines[0].unit_cost, 0.30, "under the minimum prices at the first break");
        assert!(small.notes.iter().any(|note| note.contains("minimum of 1200")));
        assert!(quote_lines(&product, &[]).is_err());
    }

    #[test]
    fn apparel_makes_a_line_per_size_with_the_upcharge_and_the_total_picks_the_break() {
        let product = polo();
        let out = quote_lines(
            &product,
            &[
                GridCell { size: "M".to_owned(), color: "Navy".to_owned(), qty: 40.0 },
                GridCell { size: "2XL".to_owned(), color: "Navy".to_owned(), qty: 8.0 },
                GridCell { size: "S".to_owned(), color: "Navy".to_owned(), qty: 0.0 },
            ],
        )
        .unwrap();
        assert_eq!(out.lines.len(), 2);
        assert_eq!(out.lines[0].label, "SYNTHETIC polo, Navy, M");
        assert_eq!((out.lines[0].unit_cost, out.lines[1].unit_cost), (12.5, 14.5), "48 in total takes the 48+ break");
        assert_eq!(out.lines[1].unit_price, 15.5, "no retail: the price starts at cost plus the size upcharge");
        assert!(out.notes.iter().any(|note| note.contains("No retail price")));
        assert!(quote_lines(&product, &[GridCell { size: "5XL".to_owned(), qty: 1.0, ..GridCell::default() }]).is_err());
        assert!(quote_lines(&product, &[GridCell { size: "M".to_owned(), color: "Pink".to_owned(), qty: 1.0 }]).is_err());
    }

    #[test]
    fn what_a_customer_sees_leaves_out_supplier_item_and_cost() {
        let safe = serde_json::to_string(&customer_safe(&coaster())).unwrap();
        assert!(!safe.contains("SYNTHETIC Supplier"));
        assert!(!safe.contains("SYN-123"));
        assert!(!safe.contains("0.3"));
    }

    #[test]
    fn a_collection_costs_its_items_and_quotes_as_one_line() {
        let conn = db();
        let coaster_id = save(&conn, &coaster(), 1).unwrap();
        let polo_id = save(&conn, &polo(), 1).unwrap();
        let set = Collection {
            name: "SYNTHETIC trade booth".to_owned(),
            price: 800.0,
            items: vec![CollectionItem { product_id: coaster_id, qty: 1200, name: String::new() }, CollectionItem { product_id: polo_id, qty: 12, name: String::new() }],
            ..Collection::default()
        };
        let id = save_collection(&conn, &set, 1).unwrap();
        let back = get_collection(&conn, id).unwrap();
        assert_eq!(back.cost, 528.0, "1200 x 0.30 + 12 x 14.00");
        assert!((back.margin.unwrap() - 0.34).abs() < 1e-9);
        let line = collection_line(&conn, id, 2.0).unwrap();
        assert_eq!((line.lines[0].qty, line.lines[0].unit_cost, line.lines[0].unit_price), (2.0, 528.0, 800.0));
        assert!(save_collection(&conn, &set, 2).is_err(), "names are unique");
        assert!(save_collection(&conn, &Collection { name: "x".to_owned(), ..Collection::default() }, 2).is_err());
    }
}

// Client commands (extension contract section 4). Pages: the products page, and the quote editor
// panel that belongs to it (contract 5f).
pub const PART: &str = "ext.products";
pub const PAGE: &str = "ext.products.board";
pub const MIGRATION: &str = include_str!("../migrations/002_products.sql");

use crate::cmd::{arg, opt, out, Ctx};
use serde_json::{json, Value};

pub fn run_board(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let search: Option<String> = opt(input, "search")?;
    Ok(json!({ "products": list(ctx.conn, search.as_deref())?, "collections": collections(ctx.conn)? }))
}

pub fn run_get(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(get(ctx.conn, arg(input, "id")?)?)
}

pub fn run_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let product: Product = arg(input, "product")?;
    let id = save(ctx.conn, &product, ctx.now)?;
    ctx.audit("ext.products.save", &format!("product:{id}"), "saved")?;
    out(get(ctx.conn, id)?)
}

pub fn run_lines(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let grid: Vec<GridCell> = arg(input, "grid")?;
    out(quote_lines(&get(ctx.conn, arg(input, "id")?)?, &grid)?)
}

pub fn run_collection_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let collection: Collection = arg(input, "collection")?;
    let id = save_collection(ctx.conn, &collection, ctx.now)?;
    ctx.audit("ext.products.collection_save", &format!("collection:{id}"), "saved")?;
    out(get_collection(ctx.conn, id)?)
}

pub fn run_collection_lines(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(collection_line(ctx.conn, arg(input, "id")?, arg(input, "sets")?)?)
}
