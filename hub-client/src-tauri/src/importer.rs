//! Import from the owner's old systems with her own OpenAI account (Hub contract 5g). A quote from
//! her quoting tool becomes a draft quote; a vendor's purchase order fills the vendor directory.
//! Names, companies, emails, phones, addresses and long numbers are replaced with placeholders
//! before the text leaves the machine and put back in the answer. A card number stops the call.
//! The key is saved encrypted on this machine by the owner and never shown again.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::cmd::{arg, opt, Ctx};
use hub_app_lib::extension::{OutsideAsk, PiiKind, OPENAI_DEFAULT_MODEL, OPENAI_IMAGE_DEFAULT_MODEL};

pub const PART: &str = "ext.import";
pub const PAGE: &str = "ext.import.board";
pub const SECRET: &str = "openai";
const MODEL_KEY: &str = "openai.model";
const IMAGE_MODEL_KEY: &str = "openai.image_model";
const LOCAL_MODEL_KEY: &str = "local.model";
const VISION_MODEL_KEY: &str = "local.vision_model";
/// A local vision model that reads handwriting and receipts. The owner may set another she has
/// pulled into Ollama.
pub const DEFAULT_VISION_MODEL: &str = "qwen3-vl:8b";
pub const DEFAULT_LOCAL_MODEL: &str = "llama3.1:8b";
const MAX_PICTURE: usize = 15 * 1024 * 1024;

const NOTES_INSTRUCTIONS: &str = "You read a photo of handwritten notes for a promotional products quote. Return one JSON object with these keys: \
title (short name of the job), customerName, customerCompany, customerEmail, number (empty), issued (empty), \
lines (array of {label, description, qty, unitPrice, optional}), taxLabel (empty), subtotal, tax, total. \
label is the item, such as Unisex tee or Trucker hat. description keeps colors, sizes, imprint and placement as written. \
qty and unitPrice are numbers; use 0 when a price is not written. optional is false. Never invent a value: \
write what is on the page and leave the rest empty.";
const MAX_FILE: usize = 10 * 1024 * 1024;

const QUOTE_INSTRUCTIONS: &str = "You read one customer quote from a promotional products business. Return one JSON object with these keys: \
title (short name of the job), customerName, customerCompany, customerEmail, number (the quote number), issued (YYYY-MM-DD or empty), \
lines (array of {label, description, qty, unitPrice, optional}), taxLabel, subtotal, tax, total. \
label is the item name. description is the full text under it, kept word for word. qty and unitPrice are numbers. \
optional is true for lines under an Additional Options heading, which are not in the total. \
Placeholders in square brackets such as [PERSON_1] stand for hidden values: copy them exactly where they belong. \
Use empty strings and 0 for anything not on the quote. Never invent a value.";

const VENDOR_INSTRUCTIONS: &str = "You read one purchase order or invoice from a supplier to a promotional products business. Return one JSON object \
about the supplier (the vendor, never the buyer or the ship-to) with these keys: name, address, phone, phone2, email, customerNo \
(the buyer's account number with this vendor), shipVia, fob, shippingTerms, payment. \
Placeholders in square brackets such as [COMPANY_1] stand for hidden values: copy them exactly where they belong. \
Use empty strings for anything not on the document. Never invent a value.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DraftLine {
    pub label: String,
    pub description: String,
    pub qty: f64,
    pub unit_price: f64,
    pub optional: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DraftQuote {
    pub title: String,
    pub customer_name: String,
    pub customer_company: String,
    pub customer_email: String,
    pub number: String,
    pub issued: String,
    pub lines: Vec<DraftLine>,
    pub tax_label: String,
    pub subtotal: f64,
    pub tax: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DraftVendor {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub phone2: String,
    pub email: String,
    pub customer_no: String,
    pub ship_via: String,
    pub fob: String,
    pub shipping_terms: String,
    pub payment: String,
}

fn err(error: rusqlite::Error) -> String {
    error.to_string()
}

fn setting(conn: &Connection, key: &str, default: &str) -> Result<String, String> {
    let saved: Option<String> = conn.query_row("SELECT value FROM ext_fab_setting WHERE key = ?1", params![key], |row| row.get(0)).optional().map_err(err)?;
    Ok(saved.filter(|value| !value.trim().is_empty()).unwrap_or_else(|| default.to_owned()))
}

pub fn model(conn: &Connection) -> Result<String, String> {
    setting(conn, MODEL_KEY, OPENAI_DEFAULT_MODEL)
}

pub fn image_model(conn: &Connection) -> Result<String, String> {
    setting(conn, IMAGE_MODEL_KEY, OPENAI_IMAGE_DEFAULT_MODEL)
}

pub fn local_model(conn: &Connection) -> Result<String, String> {
    setting(conn, LOCAL_MODEL_KEY, DEFAULT_LOCAL_MODEL)
}

pub fn vision_model(conn: &Connection) -> Result<String, String> {
    setting(conn, VISION_MODEL_KEY, DEFAULT_VISION_MODEL)
}

/// Saves one model name: `openai`, `image`, `local` or `vision`.
pub fn save_model_named(conn: &Connection, which: &str, value: &str, who: &str, now: i64) -> Result<(), String> {
    let key = match which {
        "openai" => MODEL_KEY,
        "image" => IMAGE_MODEL_KEY,
        "local" => LOCAL_MODEL_KEY,
        "vision" => VISION_MODEL_KEY,
        _ => return Err("Pick which model to set.".to_owned()),
    };
    let value = value.trim();
    if value.is_empty() || value.len() > 64 || !value.chars().all(|c| c.is_ascii_alphanumeric() || "-._:".contains(c)) {
        return Err("Give the model name exactly as OpenAI or Ollama writes it, such as gpt-6-luna or llama3.1:8b.".to_owned());
    }
    conn.execute(
        "INSERT INTO ext_fab_setting (key, value, updated_by, updated_at) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_by = excluded.updated_by, updated_at = excluded.updated_at",
        params![key, value, who, now],
    )
    .map_err(err)?;
    Ok(())
}

pub fn save_model(conn: &Connection, value: &str, who: &str, now: i64) -> Result<(), String> {
    save_model_named(conn, "openai", value, who, now)
}

pub fn picture_mime(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.len() > MAX_PICTURE {
        return Err("That picture is larger than 15 MB.".to_owned());
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Ok("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok("image/jpeg")
    } else {
        Err("Take the photo as a JPG or PNG. A phone photo works.".to_owned())
    }
}

/// A photo of her handwritten notes, read by the local vision model. Nothing leaves the computer.
pub fn read_notes(ctx: &Ctx, post: &dyn hub_core::http::HttpPost, get: &dyn hub_core::http::HttpGet, photo: &[u8]) -> Result<DraftQuote, String> {
    picture_mime(photo)?;
    let model = vision_model(ctx.conn)?;
    let answer = ctx.ask_local(
        &hub_app_lib::extension::LocalAsk { model: &model, instructions: NOTES_INSTRUCTIONS, text: "", images: &[photo.to_vec()], json: true, purpose: "read handwritten quote notes" },
        post,
        get,
    )?;
    let mut draft: DraftQuote = parse(&answer)?;
    draft.lines.retain(|line| !line.label.trim().is_empty() && line.qty > 0.0);
    if draft.lines.is_empty() {
        return Err("No items with a quantity were read from that photo. Try a sharper photo, or type the quote.".to_owned());
    }
    Ok(draft)
}

const HEADINGS: &[&str] = &[
    "from", "to", "quote", "estimate", "invoice", "issued", "date", "purchase order", "p.o.", "po no", "customer no", "vendor", "ship to", "bill to",
    "sold to", "ship via", "terms", "page", "due", "valid", "remit", "f.o.b", "fob", "shipping terms", "shipping", "payment", "payment terms",
    "delivery date", "delivery", "authorized", "authorized by", "remarks", "notes", "thank you", "subtotal", "total", "attn", "account",
    "purchase order no", "order no", "order number", "requested by", "salesperson", "rep",
];

/// Names in a document's header that the Hub may not know yet: the short word-only cells above the
/// item table, such as the customer's company on a quote or the vendor's name on a purchase order.
/// They are hidden like known names. Hiding a heading by mistake costs nothing; missing a name would.
pub fn header_names(text: &str) -> Vec<(String, PiiKind)> {
    let mut found: Vec<(String, PiiKind)> = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()).take(16) {
        let lower = line.to_lowercase();
        if ["qty", "quantity", "description", "item #", "unit price"].iter().any(|word| lower.contains(word)) {
            break;
        }
        for cell in line.split("  ").map(str::trim).filter(|cell| !cell.is_empty()) {
            let (cell, kind) = match cell.split_once(':') {
                Some((head, rest)) if ["attn", "attention", "contact", "name"].contains(&head.trim().to_lowercase().as_str()) => (rest.trim(), PiiKind::Person),
                Some(_) => continue,
                None => (cell, PiiKind::Company),
            };
            let words = cell.split_whitespace().count();
            let low = cell.to_lowercase().trim_end_matches(['.', ':', '#']).trim().to_owned();
            if cell.len() < 3 || cell.len() > 60 || words > 6 || cell.chars().any(|c| c.is_ascii_digit()) || !cell.chars().any(char::is_alphabetic) {
                continue;
            }
            if HEADINGS.iter().any(|heading| low == *heading || low.starts_with(&format!("{heading} "))) {
                continue;
            }
            if !found.iter().any(|(known, _)| known.eq_ignore_ascii_case(cell)) {
                found.push((cell.to_owned(), kind));
            }
        }
    }
    found
}

fn kind_of(file_name: &str) -> Result<&'static str, String> {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".pdf") {
        Ok("pdf")
    } else if lower.ends_with(".docx") {
        Ok("docx")
    } else if lower.ends_with(".txt") {
        Ok("txt")
    } else {
        Err("FAB Intel reads PDF, Word (.docx) and text files here.".to_owned())
    }
}

/// The document's text, or a plain reason it has none (a scan needs a PDF with text in it).
pub fn document_text(file_name: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_FILE {
        return Err("That file is larger than 10 MB.".to_owned());
    }
    let text = hub_core::documents::extract(kind_of(file_name)?, bytes)?.text;
    if text.trim().len() < 20 {
        return Err("No text came out of that file. If it is a scan, save it from the original system as a PDF.".to_owned());
    }
    Ok(text)
}

fn parse<T: for<'de> Deserialize<'de>>(answer: &str) -> Result<T, String> {
    let start = answer.find('{').ok_or("The answer had no JSON in it. Try again.")?;
    let end = answer.rfind('}').ok_or("The answer had no JSON in it. Try again.")?;
    serde_json::from_str(&answer[start..=end]).map_err(|_| "The answer could not be read as a quote. Try again.".to_owned())
}

fn ask(ctx: &Ctx, http: &dyn hub_core::http::HttpPost, text: &str, instructions: &str, purpose: &str) -> Result<hub_app_lib::extension::OutsideAnswer, String> {
    let names = header_names(text);
    let known: Vec<(&str, PiiKind)> = names.iter().map(|(name, kind)| (name.as_str(), *kind)).collect();
    let model = model(ctx.conn)?;
    ctx.ask_outside(&OutsideAsk { secret: SECRET, model: &model, instructions, text, known: &known, json: true, purpose }, http)
}

pub fn read_quote(ctx: &Ctx, http: &dyn hub_core::http::HttpPost, file_name: &str, bytes: &[u8]) -> Result<(DraftQuote, String, usize), String> {
    let text = document_text(file_name, bytes)?;
    let answer = ask(ctx, http, &text, QUOTE_INSTRUCTIONS, "import a quote")?;
    let mut draft: DraftQuote = parse(&answer.text)?;
    draft.lines.retain(|line| !line.label.trim().is_empty() && line.qty > 0.0);
    if draft.lines.is_empty() {
        return Err("No item lines were found on that quote.".to_owned());
    }
    Ok((draft, answer.sent, answer.replaced))
}

pub fn read_vendor(ctx: &Ctx, http: &dyn hub_core::http::HttpPost, file_name: &str, bytes: &[u8]) -> Result<(DraftVendor, String, usize), String> {
    let text = document_text(file_name, bytes)?;
    let answer = ask(ctx, http, &text, VENDOR_INSTRUCTIONS, "import a vendor")?;
    let draft: DraftVendor = parse(&answer.text)?;
    if draft.name.trim().is_empty() {
        return Err("No vendor name was found on that document.".to_owned());
    }
    Ok((draft, answer.sent, answer.replaced))
}

fn who(ctx: &Ctx) -> String {
    ctx.user.as_ref().map(|user| user.name.clone()).unwrap_or_else(|| "owner".to_owned())
}

fn settings(ctx: &Ctx) -> Result<Value, String> {
    let status = ctx.secret_status(SECRET)?;
    Ok(json!({
        "keyStored": status.stored,
        "keyPrefix": status.prefix,
        "model": model(ctx.conn)?,
        "defaultModel": OPENAI_DEFAULT_MODEL,
        "imageModel": image_model(ctx.conn)?,
        "localModel": local_model(ctx.conn)?,
        "visionModel": vision_model(ctx.conn)?,
        "routes": crate::routes::TASKS,
    }))
}

pub fn run_settings(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    settings(ctx)
}

pub fn run_key_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let key: String = arg(input, "key")?;
    let key = key.trim();
    if !key.starts_with("sk-") || key.len() < 20 || key.contains(char::is_whitespace) {
        return Err("That does not look like an OpenAI key. It starts with sk-.".to_owned());
    }
    ctx.save_secret(SECRET, key)?;
    ctx.audit("ext.import.key_save", "secret:openai", "saved")?;
    settings(ctx)
}

pub fn run_key_remove(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    ctx.delete_secret(SECRET)?;
    ctx.audit("ext.import.key_remove", "secret:openai", "removed")?;
    settings(ctx)
}

pub fn run_model_save(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let value: String = arg(input, "model")?;
    let which: String = opt(input, "which")?;
    save_model_named(ctx.conn, if which.is_empty() { "openai" } else { &which }, &value, &who(ctx), ctx.now)?;
    ctx.audit("ext.import.model_save", "ext_fab_setting", &value)?;
    settings(ctx)
}

pub fn run_read(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let kind: String = arg(input, "kind")?;
    let file_name: String = arg(input, "fileName")?;
    let bytes: Vec<u8> = arg(input, "bytes")?;
    let http = hub_app_lib::extension::outside_http();
    let (draft, sent, replaced) = match kind.as_str() {
        "quote" => {
            let (draft, sent, replaced) = read_quote(ctx, http, &file_name, &bytes)?;
            (serde_json::to_value(draft).map_err(|e| e.to_string())?, sent, replaced)
        }
        "vendor" => {
            let (draft, sent, replaced) = read_vendor(ctx, http, &file_name, &bytes)?;
            (serde_json::to_value(draft).map_err(|e| e.to_string())?, sent, replaced)
        }
        "notes" => {
            let (post, get) = hub_app_lib::extension::local_http();
            let draft = read_notes(ctx, post, get, &bytes)?;
            let draft = serde_json::to_value(draft).map_err(|e| e.to_string())?;
            return Ok(json!({ "kind": "quote", "draft": draft, "sent": "", "replaced": 0, "local": true }));
        }
        _ => return Err("Pick a quote, a vendor document or a photo of notes.".to_owned()),
    };
    Ok(json!({ "kind": kind, "draft": draft, "sent": sent, "replaced": replaced }))
}

/// Saves a read vendor to her vendor directory, after she checked it.
pub fn run_vendor_keep(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let draft: DraftVendor = arg(input, "vendor")?;
    let notes: String = opt(input, "notes")?;
    let vendor = crate::orders::Vendor {
        name: draft.name,
        address: draft.address,
        phone: draft.phone,
        phone2: draft.phone2,
        email: draft.email,
        customer_no: draft.customer_no,
        ship_via: draft.ship_via,
        fob: draft.fob,
        shipping_terms: draft.shipping_terms,
        payment: draft.payment,
        notes,
        ..crate::orders::Vendor::default()
    };
    let saved = crate::vendors::save_merged(ctx.conn, &vendor, ctx.now)?;
    ctx.audit("ext.import.vendor_keep", "ext_fab_vendor", &saved.name)?;
    serde_json::to_value(saved).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_core::http::{HttpPost, HttpRequest, HttpResponse};
    use std::sync::Mutex;

    struct FakeOpenAi {
        sent: Mutex<Vec<String>>,
        reply: String,
    }

    impl HttpPost for FakeOpenAi {
        fn post_json(&self, request: &HttpRequest<'_>) -> Result<HttpResponse, String> {
            let body = request.body.to_string();
            self.sent.lock().unwrap().push(body.clone());
            // Answers with whatever placeholders went out, as the model would.
            let company = body.split("[COMPANY_").nth(1).map(|rest| format!("[COMPANY_{}", &rest[..rest.find(']').unwrap() + 1])).unwrap_or_default();
            let content = self.reply.replace("{company}", &company);
            Ok(HttpResponse { status: 200, body: json!({ "choices": [{ "message": { "content": content } }] }).to_string() })
        }
    }

    fn quote_text() -> &'static str {
        "Quote                To                    Quote\n\
         SYNTHETIC Shop       SYNTHETIC Brewing Co   Number 1234567\n\
         1 SYNTHETIC St       Attn: SYNTHETIC Buyer\n\
         Sometown, WI 00000   buyer@example.com\n\
         Item        Qty     Price    Total\n\
         SYNTHETIC Pen   500   $0.39   $195.00\n"
    }

    #[test]
    fn header_names_catch_a_new_customer_and_skip_the_headings() {
        let names = header_names(quote_text());
        assert!(names.contains(&("SYNTHETIC Brewing Co".to_owned(), PiiKind::Company)));
        assert!(names.contains(&("SYNTHETIC Buyer".to_owned(), PiiKind::Person)));
        assert!(!names.iter().any(|(name, _)| name == "Quote" || name == "To" || name.contains("Pen")));
    }

    #[test]
    fn a_quote_goes_out_without_names_and_comes_back_as_a_draft() {
        // The same redaction and call the Hub's ask_outside makes, with the names this part adds.
        let names = header_names(quote_text());
        let mut pseudo = hub_core::redact::Pseudonymizer::new(&names);
        let sent = pseudo.redact(quote_text()).unwrap();
        let fake = FakeOpenAi {
            sent: Mutex::new(vec![]),
            reply: r#"{"title":"Pens","customerCompany":"{company}","lines":[{"label":"SYNTHETIC Pen","description":"Blue ink","qty":500,"unitPrice":0.39}],"subtotal":195,"total":195}"#.to_owned(),
        };
        let reply = hub_core::providers::openai_chat(&fake, "sk-SYNTHETIC-000000000000", OPENAI_DEFAULT_MODEL, QUOTE_INSTRUCTIONS, &sent, true).unwrap();
        let body = fake.sent.lock().unwrap()[0].clone();
        for gone in ["SYNTHETIC Brewing Co", "SYNTHETIC Buyer", "buyer@example.com", "1 SYNTHETIC St"] {
            assert!(!body.contains(gone), "{gone} left the machine");
        }
        let draft: DraftQuote = parse(&pseudo.restore(&reply)).unwrap();
        assert_eq!(draft.customer_company, "SYNTHETIC Shop", "the first placeholder comes back as the real name");
        assert_eq!((draft.lines.len(), draft.lines[0].unit_price), (1, 0.39));
    }

    struct FakeOllama {
        sent: Mutex<Vec<(String, String)>>,
    }

    impl HttpPost for FakeOllama {
        fn post_json(&self, request: &HttpRequest<'_>) -> Result<HttpResponse, String> {
            self.sent.lock().unwrap().push((request.url.to_owned(), request.body.to_owned()));
            let content = r#"{"title":"Team tees","customerCompany":"SYNTHETIC Club","lines":[{"label":"Unisex tee","description":"Navy, S-XL, 1 color front","qty":48,"unitPrice":0},{"label":"Scribble","qty":0}]}"#;
            Ok(HttpResponse { status: 200, body: json!({ "message": { "content": content } }).to_string() })
        }
    }

    impl hub_core::http::HttpGet for FakeOllama {
        fn get(&self, _url: &str) -> Result<HttpResponse, String> {
            Ok(HttpResponse { status: 200, body: r#"{"models":[]}"#.to_owned() })
        }
    }

    #[test]
    fn a_notes_photo_is_read_on_this_computer_into_a_draft_quote() {
        let conn = crate::money::test_db();
        let ctx = Ctx { conn: &conn, user: None, now: 1, config: None, audit: None, backup: None };
        let fake = FakeOllama { sent: Mutex::new(vec![]) };
        assert!(read_notes(&ctx, &fake, &fake, b"not a picture").is_err());
        let photo = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
        let draft = read_notes(&ctx, &fake, &fake, &photo).unwrap();
        assert_eq!((draft.lines.len(), draft.lines[0].qty, draft.customer_company.as_str()), (1, 48.0, "SYNTHETIC Club"));
        let (url, body) = fake.sent.lock().unwrap()[0].clone();
        assert!(url.starts_with("http://127.0.0.1:11434/"), "only the local model: {url}");
        assert!(body.contains(DEFAULT_VISION_MODEL) && body.contains(&hub_core::vision::base64(&photo)));
    }

    #[test]
    fn settings_refuse_a_bad_model_and_a_file_it_cannot_read() {
        let conn = crate::money::test_db();
        assert_eq!(model(&conn).unwrap(), OPENAI_DEFAULT_MODEL);
        assert!(save_model(&conn, "bad model; drop", "owner", 1).is_err());
        save_model(&conn, "gpt-6-luna", "owner", 1).unwrap();
        assert_eq!(model(&conn).unwrap(), "gpt-6-luna");
        assert!(document_text("q.xlsx", b"x").is_err());
        assert!(parse::<DraftQuote>("no json").is_err());
    }

    /// Prints what would leave the machine for a real document, for checking by hand. Run with
    /// FAB_IMPORT_SAMPLE=<path to a .txt> and --ignored --nocapture. Never commit the sample.
    #[test]
    #[ignore]
    fn print_what_would_be_sent() {
        let text = std::fs::read_to_string(std::env::var("FAB_IMPORT_SAMPLE").unwrap()).unwrap();
        let mut pseudo = hub_core::redact::Pseudonymizer::new(&header_names(&text));
        println!("{}", pseudo.redact(&text).unwrap().as_str());
    }
}
