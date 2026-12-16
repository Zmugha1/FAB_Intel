//! Artwork acceptance (the owner's Artwork Acceptance Form): the final artwork for a job on her
//! letterhead, her standard text naming the customer, and lines for signature, date and printed
//! name. When the customer accepts, the name and date are recorded on the job, and Production
//! shows the artwork as accepted.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

use crate::cmd::{arg, opt, out, Ctx};
use crate::hub::{ExtBusiness, ExtContact, HubReads};

pub const PART: &str = crate::production::PART;
pub const PAGE: &str = crate::production::PAGE;
pub const MIGRATION: &str = include_str!("../migrations/009_artwork.sql");

const TEXT_KEY: &str = "artwork.standard_text";
const MAX_IMAGE: usize = 15 * 1024 * 1024;

/// Used until the owner saves her own wording. {business} and {customer} are filled in.
pub const DEFAULT_TEXT: &str = "{business} is pleased to present the final artwork for: {customer}\n\n\
Please review this artwork for accuracy: spelling, colors, size and placement. Once you accept it, \
we will produce your order exactly as shown.\n\nThank you for the opportunity to work with you.";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artwork {
    pub id: i64,
    pub invoice_id: i64,
    pub title: String,
    pub body: String,
    pub image_mime: String,
    pub image: Vec<u8>,
    pub accepted_by: String,
    pub accepted_on: String,
    pub recorded_by: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkForm {
    pub artwork: Artwork,
    pub business: Option<ExtBusiness>,
    pub customer: ExtContact,
    pub invoice_number: String,
}

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

pub fn standard_text(conn: &Connection) -> Result<String, String> {
    let saved: Option<String> = conn.query_row("SELECT value FROM ext_fab_setting WHERE key = ?1", params![TEXT_KEY], |row| row.get(0)).optional().map_err(err)?;
    Ok(saved.filter(|text| !text.trim().is_empty()).unwrap_or_else(|| DEFAULT_TEXT.to_owned()))
}

pub fn save_standard_text(conn: &Connection, text: &str, who: &str, now: i64) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Write the text your customer reads above the artwork.".to_owned());
    }
    conn.execute(
        "INSERT INTO ext_fab_setting (key, value, updated_by, updated_at) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_by = excluded.updated_by, updated_at = excluded.updated_at",
        params![TEXT_KEY, text.trim(), who, now],
    )
    .map_err(err)?;
    Ok(())
}

/// The text with the business and customer names filled in.
pub fn fill(text: &str, business: &str, customer: &str) -> String {
    text.replace("{business}", business).replace("{customer}", customer)
}

fn customer_name(contact: &ExtContact) -> String {
    if contact.company.trim().is_empty() { contact.name.clone() } else { contact.company.clone() }
}

#[allow(clippy::too_many_arguments)]
pub fn add(conn: &Connection, hub: &dyn HubReads, invoice_id: i64, title: &str, image_mime: &str, image: &[u8], who: &str, now: i64) -> Result<i64, String> {
    let invoice = hub.invoice(invoice_id)?;
    if title.trim().is_empty() {
        return Err("Name the artwork, such as Front logo.".to_owned());
    }
    if image.is_empty() || !image_mime.starts_with("image/") {
        return Err("Add the artwork as a picture: PNG or JPG.".to_owned());
    }
    if image.len() > MAX_IMAGE {
        return Err("That picture is larger than 15 MB. Save a smaller copy and add that.".to_owned());
    }
    let business = hub.business(invoice.business_id)?.map(|business| business.name).unwrap_or_default();
    let customer = customer_name(&hub.contact(invoice.contact_id)?);
    let body = fill(&standard_text(conn)?, &business, &customer);
    conn.execute(
        "INSERT INTO ext_fab_artwork (invoice_id, title, body, image_mime, image, recorded_by, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![invoice_id, title.trim(), body, image_mime, image, who, now],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

fn read(row: &rusqlite::Row) -> rusqlite::Result<Artwork> {
    Ok(Artwork {
        id: row.get(0)?,
        invoice_id: row.get(1)?,
        title: row.get(2)?,
        body: row.get(3)?,
        image_mime: row.get(4)?,
        image: row.get::<_, Option<Vec<u8>>>(5)?.unwrap_or_default(),
        accepted_by: row.get(6)?,
        accepted_on: row.get(7)?,
        recorded_by: row.get(8)?,
    })
}

const COLUMNS: &str = "id, invoice_id, title, body, image_mime, image, accepted_by, accepted_on, recorded_by";

pub fn for_job(conn: &Connection, invoice_id: i64) -> Result<Vec<Artwork>, String> {
    let mut statement = conn.prepare(&format!("SELECT {COLUMNS} FROM ext_fab_artwork WHERE invoice_id = ?1 ORDER BY id")).map_err(err)?;
    let rows = statement.query_map(params![invoice_id], read).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub fn get(conn: &Connection, id: i64) -> Result<Artwork, String> {
    conn.query_row(&format!("SELECT {COLUMNS} FROM ext_fab_artwork WHERE id = ?1"), params![id], read).optional().map_err(err)?.ok_or_else(|| "That artwork is not on file.".to_owned())
}

/// The customer accepted: who signed and the date on the form.
pub fn accept(conn: &Connection, id: i64, accepted_by: &str, accepted_on: &str) -> Result<(), String> {
    get(conn, id)?;
    if accepted_by.trim().is_empty() {
        return Err("Write the name of the person who accepted the artwork.".to_owned());
    }
    if !crate::production::is_date(accepted_on) {
        return Err("Give the date it was accepted as YYYY-MM-DD.".to_owned());
    }
    conn.execute("UPDATE ext_fab_artwork SET accepted_by = ?2, accepted_on = ?3 WHERE id = ?1", params![id, accepted_by.trim(), accepted_on]).map_err(err)?;
    Ok(())
}

/// For Production: no artwork, waiting on the customer, or every piece accepted.
pub fn status(conn: &Connection, invoice_id: i64) -> Result<&'static str, String> {
    let (all, accepted): (i64, i64) = conn
        .query_row("SELECT COUNT(*), COUNT(NULLIF(accepted_by, '')) FROM ext_fab_artwork WHERE invoice_id = ?1", params![invoice_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(err)?;
    Ok(match (all, accepted) {
        (0, _) => "none",
        (all, accepted) if accepted == all => "accepted",
        _ => "waiting",
    })
}

pub fn form(conn: &Connection, hub: &dyn HubReads, id: i64) -> Result<ArtworkForm, String> {
    let artwork = get(conn, id)?;
    let invoice = hub.invoice(artwork.invoice_id)?;
    Ok(ArtworkForm { business: hub.business(invoice.business_id)?, customer: hub.contact(invoice.contact_id)?, invoice_number: invoice.number, artwork })
}

fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned())
}

fn listing(ctx: &Ctx, invoice_id: i64) -> Result<Value, String> {
    // The list leaves the pictures out; the form brings one.
    let items: Vec<Value> = for_job(ctx.conn, invoice_id)?
        .into_iter()
        .map(|art| json!({ "id": art.id, "title": art.title, "acceptedBy": art.accepted_by, "acceptedOn": art.accepted_on, "recordedBy": art.recorded_by }))
        .collect();
    Ok(json!({ "artworks": items, "status": status(ctx.conn, invoice_id)?, "standardText": standard_text(ctx.conn)? }))
}

pub fn run_list(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    listing(ctx, arg(input, "id")?)
}

pub fn run_add(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let id: i64 = arg(input, "id")?;
    let title: String = arg(input, "title")?;
    let mime: String = arg(input, "mime")?;
    let bytes: Vec<u8> = arg(input, "bytes")?;
    let made = add(ctx.conn, ctx, id, &title, &mime, &bytes, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.artwork_add", &format!("artwork:{made}"), &title)?;
    listing(ctx, id)
}

pub fn run_accept(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let artwork: i64 = arg(input, "artwork")?;
    let by: String = arg(input, "acceptedBy")?;
    let on: String = arg(input, "acceptedOn")?;
    accept(ctx.conn, artwork, &by, &on)?;
    ctx.audit("ext.production.artwork_accept", &format!("artwork:{artwork}"), &format!("accepted {on}"))?;
    listing(ctx, get(ctx.conn, artwork)?.invoice_id)
}

/// Outside calls use the owner's own OpenAI account, so only the owner makes them.
fn require_owner(ctx: &Ctx) -> Result<(), String> {
    let owner = ctx.config.map(|config| config.policy.approver_role.clone()).unwrap_or_else(|| "owner".to_owned());
    match &ctx.user {
        Some(user) if user.role != owner => Err("Only the owner makes art with her OpenAI account.".to_owned()),
        _ => Ok(()),
    }
}

/// An artwork concept from a written description, made with her OpenAI account. Only the
/// description goes, with names hidden; no file is sent. The picture is kept on the job as
/// artwork waiting for the customer to accept, like any other.
pub fn run_concept(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let prompt: String = arg(input, "prompt")?;
    let title: String = opt(input, "title")?;
    let size: String = opt(input, "size")?;
    let transparent: bool = opt(input, "transparent")?;
    let invoice = ctx.invoice(id)?;
    let customer = ctx.contact(invoice.contact_id)?;
    let known = [(customer.name.as_str(), hub_app_lib::extension::PiiKind::Person), (customer.company.as_str(), hub_app_lib::extension::PiiKind::Company)];
    let model = crate::importer::image_model(ctx.conn)?;
    let image = ctx.make_image_outside(
        &hub_app_lib::extension::ImageAsk { secret: "openai", model: &model, prompt: &prompt, known: &known, size: &size, transparent, purpose: "artwork concept" },
        hub_app_lib::extension::outside_http(),
    )?;
    let title = if title.trim().is_empty() { "Concept".to_owned() } else { title };
    let made = add(ctx.conn, ctx, id, &title, "image/png", &image.png, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.artwork_concept", &format!("artwork:{made}"), &title)?;
    let mut out = listing(ctx, id)?;
    out["sent"] = json!(image.sent);
    Ok(out)
}

pub fn run_form(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    out(form(ctx.conn, ctx, arg(input, "artwork")?)?)
}

pub fn run_text_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let text: String = arg(input, "text")?;
    save_standard_text(ctx.conn, &text, &who(ctx), ctx.now)?;
    ctx.audit("ext.production.artwork_text_save", "ext_fab_setting", "standard text")?;
    let id: Option<i64> = opt(input, "id")?;
    match id {
        Some(id) => listing(ctx, id),
        None => Ok(json!({ "standardText": standard_text(ctx.conn)? })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};

    #[test]
    fn artwork_goes_out_with_her_text_and_comes_back_accepted() {
        let conn = crate::money::test_db();
        let hub = FakeHub { invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC tee", 24.0, 5.0, 12.0)])], ..FakeHub::default() };
        assert_eq!(status(&conn, 1).unwrap(), "none");
        assert!(add(&conn, &hub, 1, "Front logo", "application/pdf", b"x", "staff", 1).is_err(), "a picture only");
        save_standard_text(&conn, "{business} presents the artwork for {customer}. Check it.", "owner", 1).unwrap();
        let id = add(&conn, &hub, 1, "Front logo", "image/png", &[137, 80, 78, 71], "staff", 2).unwrap();
        assert_eq!(status(&conn, 1).unwrap(), "waiting");
        let sheet = form(&conn, &hub, id).unwrap();
        assert!(sheet.artwork.body.ends_with("presents the artwork for SYNTHETIC Tap. Check it."));
        assert_eq!(sheet.artwork.image, vec![137, 80, 78, 71]);
        assert!(accept(&conn, id, "SYNTHETIC Buyer", "soon").is_err());
        accept(&conn, id, "SYNTHETIC Buyer", "2026-12-16").unwrap();
        assert_eq!(status(&conn, 1).unwrap(), "accepted");
        assert_eq!(get(&conn, id).unwrap().accepted_by, "SYNTHETIC Buyer");
    }

    #[test]
    fn the_starting_text_names_both_sides() {
        let conn = crate::money::test_db();
        let text = fill(&standard_text(&conn).unwrap(), "SYNTHETIC Shop", "SYNTHETIC Tap");
        assert!(text.starts_with("SYNTHETIC Shop is pleased to present the final artwork for: SYNTHETIC Tap"));
    }
}
