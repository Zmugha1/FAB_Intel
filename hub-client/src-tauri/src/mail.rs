//! Her email in FAB Intel: Titan (GoDaddy) and Gmail over the standard mail connection (IMAP to
//! read, SMTP to send), with her password or a Gmail app password saved as a Hub secret. Mail is
//! read and kept on this computer only and never goes to any AI. A message lands on a job when it
//! names the job's invoice, quote or purchase order number, or when it comes from the only open
//! job's customer. Mail sent from a job is kept with the job.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::cmd::{arg, opt, Ctx};
use crate::connect::{require_owner, Conn, Settings};
use crate::hub::HubReads;

/// The newest messages read per sync, and how far back the first sync looks.
const MAX_PER_SYNC: usize = 150;
const FIRST_SYNC_DAYS: i64 = 30;
/// A message larger than this is read only up to it: enough for the text and attachment names.
const MAX_MESSAGE_BYTES: usize = 512 * 1024;
const MAX_BODY_CHARS: usize = 20_000;
const MAX_ATTACH_BYTES: usize = 20 * 1024 * 1024;

pub trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

/// Opens an encrypted connection to a mail server. A trait so tests stand in a server.
pub trait ImapOpen {
    fn open(&self, host: &str, port: u16) -> Result<Box<dyn Stream>, String>;
}

pub struct LiveImap;

impl ImapOpen for LiveImap {
    fn open(&self, host: &str, port: u16) -> Result<Box<dyn Stream>, String> {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|error| error.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from(host.to_owned()).map_err(|_| format!("{host} is not a mail server name."))?;
        let client = rustls::ClientConnection::new(Arc::new(config), name).map_err(|error| error.to_string())?;
        let tcp = TcpStream::connect((host, port)).map_err(|error| format!("Could not reach {host}. Check the server name and the internet connection. ({error})"))?;
        tcp.set_read_timeout(Some(Duration::from_secs(30))).map_err(|error| error.to_string())?;
        tcp.set_write_timeout(Some(Duration::from_secs(30))).map_err(|error| error.to_string())?;
        Ok(Box::new(rustls::StreamOwned::new(client, tcp)))
    }
}

/// A plain IMAP session: one command at a time, each with its own tag.
struct Session {
    reader: BufReader<Box<dyn Stream>>,
    next: u32,
}

/// One tagged reply: the untagged lines, any literals (message bodies) in order, and whether OK.
struct Reply {
    lines: Vec<String>,
    literals: Vec<Vec<u8>>,
    ok: bool,
    status: String,
}

fn quoted(text: &str) -> Result<String, String> {
    if !text.is_ascii() || text.contains(['\r', '\n']) {
        return Err("The address or password has characters the mail server cannot take. Use an app password.".to_owned());
    }
    Ok(format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"")))
}

impl Session {
    fn start(stream: Box<dyn Stream>) -> Result<Self, String> {
        let mut session = Session { reader: BufReader::new(stream), next: 1 };
        let greeting = session.line()?;
        if !greeting.starts_with("* OK") && !greeting.starts_with("* PREAUTH") {
            return Err("The mail server did not answer as a mail server.".to_owned());
        }
        Ok(session)
    }

    fn line(&mut self) -> Result<String, String> {
        let mut buf = Vec::new();
        let read = self.reader.read_until(b'\n', &mut buf).map_err(|error| format!("The mail server stopped answering. ({error})"))?;
        if read == 0 {
            return Err("The mail server closed the connection.".to_owned());
        }
        Ok(String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_owned())
    }

    fn command(&mut self, text: &str) -> Result<Reply, String> {
        let tag = format!("a{}", self.next);
        self.next += 1;
        let stream = self.reader.get_mut();
        stream.write_all(format!("{tag} {text}\r\n").as_bytes()).map_err(|error| error.to_string())?;
        stream.flush().map_err(|error| error.to_string())?;
        let mut reply = Reply { lines: vec![], literals: vec![], ok: false, status: String::new() };
        loop {
            let mut line = self.line()?;
            // A literal: {n} at the end of the line, then n bytes, then the rest of the line.
            while let Some(size) = literal_size(&line) {
                let mut literal = vec![0u8; size];
                self.reader.read_exact(&mut literal).map_err(|error| error.to_string())?;
                reply.literals.push(literal);
                line.push_str(&self.line()?);
            }
            if let Some(rest) = line.strip_prefix(&format!("{tag} ")) {
                reply.ok = rest.starts_with("OK");
                reply.status = rest.to_owned();
                return Ok(reply);
            }
            reply.lines.push(line);
        }
    }
}

fn literal_size(line: &str) -> Option<usize> {
    let open = line.rfind('{')?;
    line.strip_suffix('}')?[open + 1..].parse().ok()
}

fn login(open: &dyn ImapOpen, settings: &Settings, password: &str) -> Result<Session, String> {
    let stream = open.open(&settings.imap_host, settings.imap_port)?;
    let mut session = Session::start(stream)?;
    let reply = session.command(&format!("LOGIN {} {}", quoted(&settings.address)?, quoted(password)?))?;
    if !reply.ok {
        return Err(if settings.imap_host.contains("gmail") {
            "Gmail refused the sign-in. Use an app password (Google Account, Security, 2-Step Verification, App passwords), not the Gmail password.".to_owned()
        } else {
            "The mail server refused the address or password.".to_owned()
        });
    }
    Ok(session)
}

/// Signs in and out, reading nothing.
pub fn test(open: &dyn ImapOpen, settings: &Settings, password: &str) -> Result<String, String> {
    let mut session = login(open, settings, password)?;
    let reply = session.command("SELECT INBOX")?;
    let _ = session.command("LOGOUT");
    if !reply.ok {
        return Err("Signed in, but the inbox could not be opened.".to_owned());
    }
    Ok(format!("Signed in to {} and opened the inbox.", settings.address))
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A date as IMAP SEARCH wants it: 22-Nov-2026.
fn imap_date(seconds: i64) -> String {
    let day = crate::production::today(seconds);
    let parts: Vec<&str> = day.split('-').collect();
    let month: usize = parts[1].parse().unwrap_or(1);
    format!("{}-{}-{}", parts[2].trim_start_matches('0'), MONTHS[month - 1], parts[0])
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mail {
    pub id: i64,
    pub connection_id: i64,
    pub direction: String,
    pub from_addr: String,
    pub from_name: String,
    pub to_addrs: String,
    pub subject: String,
    pub sent_at: i64,
    pub body: String,
    pub attachments: String,
    pub invoice_id: Option<i64>,
    pub job: String,
    pub matched_by: String,
}

/// What a message says, read from its raw text.
#[derive(Debug, Default)]
struct Parsed {
    message_id: String,
    from_addr: String,
    from_name: String,
    to: String,
    subject: String,
    sent_at: i64,
    body: String,
    attachments: Vec<String>,
}

fn parse(raw: &[u8]) -> Option<Parsed> {
    use mail_parser::MimeHeaders;
    let message = mail_parser::MessageParser::default().parse(raw)?;
    let from = message.from().and_then(|address| address.first());
    let to = message
        .to()
        .map(|address| address.iter().filter_map(|a| a.address()).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    let mut body = message.body_text(0).map(|text| text.into_owned()).unwrap_or_default();
    if body.trim().is_empty() {
        body = message.body_html(0).map(|html| strip_tags(&html)).unwrap_or_default();
    }
    Some(Parsed {
        message_id: message.message_id().unwrap_or_default().to_owned(),
        from_addr: from.and_then(|a| a.address()).unwrap_or_default().to_lowercase(),
        from_name: from.and_then(|a| a.name()).unwrap_or_default().to_owned(),
        to,
        subject: message.subject().unwrap_or_default().to_owned(),
        sent_at: message.date().map(|date| date.to_timestamp()).unwrap_or(0),
        body: body.chars().take(MAX_BODY_CHARS).collect(),
        attachments: message.attachments().filter_map(|part| part.attachment_name().map(str::to_owned)).collect(),
    })
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The numbers a message can name, longest first so INV-0001-F1 wins over INV-0001: each with the
/// invoice it belongs to.
fn job_numbers(conn: &Connection, hub: &dyn HubReads) -> Result<Vec<(String, i64)>, String> {
    let mut numbers = Vec::new();
    for id in hub.invoice_ids()? {
        let invoice = hub.invoice(id)?;
        numbers.push((invoice.number.to_uppercase(), id));
        if let Some(quote) = invoice.quote_number {
            numbers.push((quote.to_uppercase(), id));
        }
    }
    let mut statement = conn.prepare("SELECT number, invoice_id FROM ext_fab_purchase_order").map_err(|e| e.to_string())?;
    let rows = statement.query_map([], |r| Ok((r.get::<_, String>(0)?.to_uppercase(), r.get::<_, i64>(1)?))).map_err(|e| e.to_string())?;
    for row in rows {
        numbers.push(row.map_err(|e| e.to_string())?);
    }
    numbers.retain(|(number, _)| number.len() >= 4);
    numbers.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
    Ok(numbers)
}

pub(crate) fn names(text: &str, number: &str) -> bool {
    let upper = text.to_uppercase();
    let mut from = 0;
    while let Some(at) = upper[from..].find(number) {
        let start = from + at;
        let end = start + number.len();
        let before = upper[..start].chars().next_back();
        let after = upper[end..].chars().next();
        let edge = |c: Option<char>| c.map_or(true, |c| !(c.is_ascii_alphanumeric() || c == '-'));
        if edge(before) && edge(after) {
            return true;
        }
        from = end;
    }
    false
}

/// Which job a message belongs to, and why. A number in the subject, then in the body, then the
/// customer's email when exactly one open job is hers.
fn match_job(conn: &Connection, hub: &dyn HubReads, numbers: &[(String, i64)], subject: &str, body: &str, from: &str) -> Result<Option<(i64, String)>, String> {
    for (place, text) in [("subject", subject), ("message", body)] {
        if let Some((number, id)) = numbers.iter().find(|(number, _)| names(text, number)) {
            return Ok(Some((*id, format!("{number} in the {place}"))));
        }
    }
    if from.is_empty() {
        return Ok(None);
    }
    let _ = conn;
    let mut found = Vec::new();
    for id in hub.invoice_ids()? {
        let invoice = hub.invoice(id)?;
        if invoice.status == "void" || invoice.balance <= 0.0 && invoice.status == "paid" {
            continue;
        }
        if hub.contact(invoice.contact_id).map(|c| c.email.trim().eq_ignore_ascii_case(from)).unwrap_or(false) {
            found.push(id);
        }
    }
    Ok(match found.as_slice() {
        [only] => Some((*only, "the customer's email, her only open job".to_owned())),
        _ => None,
    })
}

fn keep(conn: &Connection, hub: &dyn HubReads, numbers: &[(String, i64)], connection_id: i64, uid: i64, parsed: &Parsed, now: i64) -> Result<bool, String> {
    let matched = match_job(conn, hub, numbers, &parsed.subject, &parsed.body, &parsed.from_addr)?;
    let changed = conn
        .execute(
            "INSERT OR IGNORE INTO ext_fab_mail (connection_id, direction, uid, message_id, from_addr, from_name, to_addrs, subject, sent_at, body, attachments, invoice_id, matched_by, created_at)
             VALUES (?1, 'in', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                connection_id,
                uid,
                parsed.message_id,
                parsed.from_addr,
                parsed.from_name,
                parsed.to,
                parsed.subject,
                parsed.sent_at,
                parsed.body,
                parsed.attachments.join(", "),
                matched.as_ref().map(|m| m.0),
                matched.as_ref().map(|m| m.1.clone()).unwrap_or_default(),
                now
            ],
        )
        .map_err(|e| e.to_string())?;
    Ok(changed == 1)
}

fn last_uid(conn: &Connection, connection_id: i64) -> Result<i64, String> {
    conn.query_row("SELECT COALESCE(MAX(uid), 0) FROM ext_fab_mail WHERE connection_id = ?1 AND direction = 'in'", params![connection_id], |r| r.get(0)).map_err(|e| e.to_string())
}

/// Reads new inbox mail since the last sync (the last 30 days the first time) and files it.
pub fn sync(conn: &Connection, hub: &dyn HubReads, open: &dyn ImapOpen, c: &Conn, password: &str, now: i64) -> Result<String, String> {
    let mut session = login(open, &c.settings, password)?;
    let select = session.command("SELECT INBOX")?;
    if !select.ok {
        return Err("Signed in, but the inbox could not be opened.".to_owned());
    }
    let since = last_uid(conn, c.id)?;
    let search = if since > 0 { format!("UID SEARCH UID {}:*", since + 1) } else { format!("UID SEARCH SINCE {}", imap_date(now - FIRST_SYNC_DAYS * 86_400)) };
    let found = session.command(&search)?;
    let mut uids: Vec<i64> = found
        .lines
        .iter()
        .filter_map(|line| line.strip_prefix("* SEARCH"))
        .flat_map(|rest| rest.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<i64>>())
        .filter(|uid| *uid > since)
        .collect();
    uids.sort_unstable();
    if uids.len() > MAX_PER_SYNC {
        uids = uids.split_off(uids.len() - MAX_PER_SYNC);
    }
    let numbers = job_numbers(conn, hub)?;
    let (mut kept, mut on_jobs) = (0, 0);
    for uid in &uids {
        let reply = session.command(&format!("UID FETCH {uid} (BODY.PEEK[]<0.{MAX_MESSAGE_BYTES}>)"))?;
        let Some(raw) = reply.literals.first() else { continue };
        let Some(parsed) = parse(raw) else { continue };
        if keep(conn, hub, &numbers, c.id, *uid, &parsed, now)? {
            kept += 1;
            if match_job(conn, hub, &numbers, &parsed.subject, &parsed.body, &parsed.from_addr)?.is_some() {
                on_jobs += 1;
            }
        }
    }
    let _ = session.command("LOGOUT");
    Ok(format!("{kept} new messages, {on_jobs} filed on jobs."))
}

const SELECT: &str = "SELECT id, connection_id, direction, from_addr, from_name, to_addrs, subject, sent_at, body, attachments, invoice_id, matched_by FROM ext_fab_mail";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Mail> {
    Ok(Mail {
        id: r.get(0)?,
        connection_id: r.get(1)?,
        direction: r.get(2)?,
        from_addr: r.get(3)?,
        from_name: r.get(4)?,
        to_addrs: r.get(5)?,
        subject: r.get(6)?,
        sent_at: r.get(7)?,
        body: r.get(8)?,
        attachments: r.get(9)?,
        invoice_id: r.get(10)?,
        job: String::new(),
        matched_by: r.get(11)?,
    })
}

fn with_jobs(hub: &dyn HubReads, mut list: Vec<Mail>) -> Vec<Mail> {
    for mail in &mut list {
        if let Some(id) = mail.invoice_id {
            mail.job = hub.invoice(id).map(|i| format!("{} {}", i.number, i.title)).unwrap_or_default();
        }
    }
    list
}

/// Mail for the Mail page: everything newest first, or only what is not on a job yet.
pub fn list(conn: &Connection, hub: &dyn HubReads, unfiled: bool, search: &str) -> Result<Vec<Mail>, String> {
    let filter = if unfiled { " WHERE invoice_id IS NULL" } else { "" };
    let mut statement = conn.prepare(&format!("{SELECT}{filter} ORDER BY sent_at DESC, id DESC LIMIT 300")).map_err(|e| e.to_string())?;
    let rows = statement.query_map([], row).map_err(|e| e.to_string())?;
    let mut list = rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let search = search.trim().to_lowercase();
    if !search.is_empty() {
        list.retain(|m| [&m.subject, &m.from_addr, &m.from_name, &m.to_addrs, &m.body].iter().any(|t| t.to_lowercase().contains(&search)));
    }
    Ok(with_jobs(hub, list))
}

/// Mail on one job, oldest first, for the job card.
pub fn on_job(conn: &Connection, hub: &dyn HubReads, invoice_id: i64) -> Result<Vec<Mail>, String> {
    let mut statement = conn.prepare(&format!("{SELECT} WHERE invoice_id = ?1 ORDER BY sent_at, id")).map_err(|e| e.to_string())?;
    let rows = statement.query_map(params![invoice_id], row).map_err(|e| e.to_string())?;
    Ok(with_jobs(hub, rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?))
}

pub fn assign(conn: &Connection, hub: &dyn HubReads, id: i64, invoice_id: Option<i64>, who: &str) -> Result<(), String> {
    if let Some(invoice_id) = invoice_id {
        hub.invoice(invoice_id)?;
    }
    let how = if invoice_id.is_some() { format!("filed by {who}") } else { String::new() };
    let changed = conn.execute("UPDATE ext_fab_mail SET invoice_id = ?2, matched_by = ?3 WHERE id = ?1", params![id, invoice_id, how]).map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("That message is not in the list.".to_owned());
    }
    Ok(())
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Attachment {
    pub name: String,
    #[serde(default)]
    pub mime: String,
    /// The file, base64.
    pub data: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outgoing {
    pub to: String,
    #[serde(default)]
    pub cc: String,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

fn addresses(text: &str) -> Result<Vec<lettre::message::Mailbox>, String> {
    text.split([',', ';'])
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| a.parse::<lettre::message::Mailbox>().map_err(|_| format!("{a} is not an email address.")))
        .collect()
}

/// Builds the message: plain text, her attachments, from her address.
pub fn build(from: &Settings, from_name: &str, out: &Outgoing) -> Result<lettre::Message, String> {
    use lettre::message::{header::ContentType, Attachment as Part, MultiPart, SinglePart};
    let to = addresses(&out.to)?;
    if to.is_empty() {
        return Err("Enter who the email goes to.".to_owned());
    }
    if out.subject.trim().is_empty() {
        return Err("Enter a subject.".to_owned());
    }
    let sender = format!("{} <{}>", from_name.replace(['<', '>', '"'], ""), from.address).parse::<lettre::message::Mailbox>().map_err(|_| "The sending address is not valid.".to_owned())?;
    let mut builder = lettre::Message::builder().from(sender).subject(out.subject.trim());
    for mailbox in to {
        builder = builder.to(mailbox);
    }
    for mailbox in addresses(&out.cc)? {
        builder = builder.cc(mailbox);
    }
    let mut multipart = MultiPart::mixed().singlepart(SinglePart::plain(out.body.clone()));
    let mut total = 0;
    for file in &out.attachments {
        let bytes = hub_core::vision::base64_decode(&file.data).map_err(|_| format!("{} could not be read.", file.name))?;
        total += bytes.len();
        if total > MAX_ATTACH_BYTES {
            return Err("Attachments are over 20 MB together. Send fewer or smaller files.".to_owned());
        }
        let mime = if file.mime.is_empty() { "application/octet-stream" } else { &file.mime };
        let kind = ContentType::parse(mime).unwrap_or(ContentType::parse("application/octet-stream").map_err(|e| e.to_string())?);
        multipart = multipart.singlepart(Part::new(file.name.clone()).body(bytes, kind));
    }
    builder.multipart(multipart).map_err(|error| error.to_string())
}

/// Sends a built message. A trait so tests never touch a mail server.
pub trait SmtpSend {
    fn send(&self, settings: &Settings, password: &str, message: &lettre::Message) -> Result<(), String>;
}

pub struct LiveSmtp;

impl SmtpSend for LiveSmtp {
    fn send(&self, settings: &Settings, password: &str, message: &lettre::Message) -> Result<(), String> {
        use lettre::transport::smtp::authentication::Credentials;
        use lettre::Transport;
        let builder = if settings.smtp_port == 465 {
            lettre::SmtpTransport::relay(&settings.smtp_host)
        } else {
            lettre::SmtpTransport::starttls_relay(&settings.smtp_host)
        }
        .map_err(|error| error.to_string())?;
        let transport = builder.port(settings.smtp_port).credentials(Credentials::new(settings.address.clone(), password.to_owned())).timeout(Some(Duration::from_secs(60))).build();
        transport.send(message).map(|_| ()).map_err(|error| format!("The mail server did not take the email. {error}"))
    }
}

/// Sends from one of her mail connections and keeps a copy on the job.
pub fn send(conn: &Connection, smtp: &dyn SmtpSend, c: &Conn, password: &str, from_name: &str, out: &Outgoing, invoice_id: Option<i64>, now: i64) -> Result<i64, String> {
    if c.kind != "email" {
        return Err("Pick one of your email connections to send from.".to_owned());
    }
    let message = build(&c.settings, from_name, out)?;
    smtp.send(&c.settings, password, &message)?;
    let names: Vec<String> = out.attachments.iter().map(|a| a.name.clone()).collect();
    conn.execute(
        "INSERT INTO ext_fab_mail (connection_id, direction, uid, message_id, from_addr, from_name, to_addrs, subject, sent_at, body, attachments, invoice_id, matched_by, created_at)
         VALUES (?1, 'out', 0, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?7)",
        params![
            c.id,
            format!("sent-{now}-{}", out.subject.len()),
            c.settings.address,
            from_name,
            [out.to.trim(), out.cc.trim()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", "),
            out.subject.trim(),
            now,
            out.body.chars().take(MAX_BODY_CHARS).collect::<String>(),
            names.join(", "),
            invoice_id,
            if invoice_id.is_some() { "sent from the job" } else { "" },
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

fn senders(conn: &Connection) -> Result<Vec<Value>, String> {
    Ok(crate::connect::list(conn)?.into_iter().filter(|c| c.kind == "email").map(|c| json!({ "id": c.id, "label": c.label, "address": c.settings.address })).collect())
}

pub fn run_list(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let unfiled: bool = opt(input, "unfiled")?;
    let search: String = opt(input, "search")?;
    Ok(json!({ "mail": list(ctx.conn, ctx, unfiled, &search)?, "senders": senders(ctx.conn)?, "jobs": jobs(ctx)? }))
}

fn jobs(hub: &dyn HubReads) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for id in hub.invoice_ids()?.into_iter().rev() {
        let invoice = hub.invoice(id)?;
        if invoice.status != "void" {
            out.push(json!({ "id": id, "label": format!("{} {}", invoice.number, invoice.title) }));
        }
    }
    Ok(out)
}

pub fn run_assign(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let id: i64 = arg(input, "id")?;
    let invoice_id: Option<i64> = opt(input, "invoiceId")?;
    assign(ctx.conn, ctx, id, invoice_id, &crate::connect::who(ctx))?;
    ctx.audit("ext.connect.mail_assign", &format!("mail:{id}"), &invoice_id.map(|i| format!("invoice:{i}")).unwrap_or_else(|| "unfiled".to_owned()))?;
    run_list(ctx, input)
}

pub fn run_send(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let connection_id: i64 = arg(input, "connectionId")?;
    let invoice_id: Option<i64> = opt(input, "invoiceId")?;
    let out: Outgoing = arg(input, "mail")?;
    let c = crate::connect::get(ctx.conn, connection_id)?;
    let password = ctx.load_secret(&crate::connect::secret_name(c.id))?.ok_or("No password is saved for that email. Add it on Connections.")?;
    if let Some(id) = invoice_id {
        ctx.invoice(id)?;
    }
    let from_name = ctx.user.as_ref().map(|u| u.name.clone()).unwrap_or_default();
    let id = send(ctx.conn, &LiveSmtp, &c, &password, &from_name, &out, invoice_id, ctx.now)?;
    ctx.audit("ext.connect.mail_send", &format!("mail:{id}"), &format!("{} attachments", out.attachments.len()))?;
    Ok(json!({ "sent": id }))
}

/// The job card's mail and who to write to. Anyone on Production sees the mail filed on a job.
pub fn run_job(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    let invoice_id: i64 = arg(input, "invoiceId")?;
    let invoice = ctx.invoice(invoice_id)?;
    let email = ctx.contact(invoice.contact_id).map(|c| c.email).unwrap_or_default();
    let owner = require_owner(ctx).is_ok();
    Ok(json!({
        "mail": on_job(ctx.conn, ctx, invoice_id)?,
        "customerEmail": email,
        "number": invoice.number,
        "senders": if owner { senders(ctx.conn)? } else { vec![] },
        "canSend": owner,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::fake::{invoice, line, FakeHub};
    use crate::money::test_db;
    use std::cell::RefCell;
    use std::io::Cursor;
    use std::rc::Rc;

    /// A scripted mail server: the replies are written ahead, what the app says is kept.
    struct Script {
        input: Cursor<Vec<u8>>,
        said: Rc<RefCell<Vec<u8>>>,
    }
    impl Read for Script {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(buf)
        }
    }
    impl Write for Script {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.said.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    struct FakeServer {
        script: Vec<u8>,
        said: Rc<RefCell<Vec<u8>>>,
    }
    impl ImapOpen for FakeServer {
        fn open(&self, host: &str, port: u16) -> Result<Box<dyn Stream>, String> {
            assert_eq!((host, port), ("imap.titan.email", 993));
            Ok(Box::new(Script { input: Cursor::new(self.script.clone()), said: self.said.clone() }))
        }
    }

    fn settings() -> Settings {
        Settings { address: "orders@example.com".to_owned(), imap_host: "imap.titan.email".to_owned(), imap_port: 993, smtp_host: "smtp.titan.email".to_owned(), smtp_port: 465, ..Default::default() }
    }

    fn message(subject: &str, from: &str, body: &str) -> Vec<u8> {
        format!("Message-ID: <{subject}@example.com>\r\nFrom: SYNTHETIC Vendor <{from}>\r\nTo: orders@example.com\r\nSubject: {subject}\r\nDate: Tue, 22 Dec 2026 10:00:00 -0600\r\nContent-Type: text/plain\r\n\r\n{body}\r\n").into_bytes()
    }

    fn fetch(tag: u32, uid: u32, raw: &[u8]) -> Vec<u8> {
        let mut out = format!("* 1 FETCH (UID {uid} BODY[]<0> {{{}}}\r\n", raw.len()).into_bytes();
        out.extend_from_slice(raw);
        out.extend_from_slice(format!(")\r\na{tag} OK FETCH completed\r\n").as_bytes());
        out
    }

    #[test]
    fn quoting_escapes_and_literals_are_sized() {
        assert_eq!(quoted("pa\"ss\\word").unwrap(), "\"pa\\\"ss\\\\word\"");
        assert!(quoted("pässword").is_err());
        assert_eq!(literal_size("* 1 FETCH (BODY[] {123}"), Some(123));
        assert_eq!(literal_size("a1 OK done"), None);
        assert_eq!(imap_date(1_798_588_800), "30-Dec-2026");
    }

    #[test]
    fn a_wrong_gmail_password_says_to_use_an_app_password() {
        let said = Rc::new(RefCell::new(vec![]));
        let server = FakeServer { script: b"* OK ready\r\na1 NO [AUTHENTICATIONFAILED] Invalid credentials\r\n".to_vec(), said };
        let mut gmail = settings();
        gmail.imap_host = "imap.titan.email".to_owned();
        assert!(test(&server, &gmail, "wrong").unwrap_err().contains("refused"));
        let server = FakeServer { script: b"* OK ready\r\na1 OK LOGIN done\r\na2 OK SELECT done\r\na3 OK bye\r\n".to_vec(), said: Rc::new(RefCell::new(vec![])) };
        assert!(test(&server, &settings(), "right").unwrap().contains("opened the inbox"));
    }

    #[test]
    fn new_mail_is_read_once_and_filed_on_the_job_it_names() {
        let conn = test_db();
        let hub = FakeHub { invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC tee", 24.0, 5.0, 12.0)]), invoice(2, "INV-0002", vec![line("SYNTHETIC cap", 1.0, 1.0, 2.0)])], ..FakeHub::default() };
        conn.execute("INSERT INTO ext_fab_purchase_order (number, invoice_id, invoice_number, vendor, created_at, updated_at) VALUES ('INV-0002-P1', 2, 'INV-0002', 'SYNTHETIC Mills', 1, 1)", []).unwrap();
        let c_id = crate::connect::save(&conn, None, "email", "Titan", &settings(), "o", 1).unwrap();
        let c = crate::connect::get(&conn, c_id).unwrap();
        let first = message("Proof for INV-0001", "vendor@example.com", "Attached.");
        let second = message("Ship date", "mills@example.com", "Your PO inv-0002-p1 ships Monday.");
        let third = message("Hello", "stranger@example.com", "Nothing about a job.");
        let mut script = b"* OK ready\r\na1 OK LOGIN\r\n* 3 EXISTS\r\na2 OK SELECT\r\n* SEARCH 7 8 9\r\na3 OK SEARCH\r\n".to_vec();
        script.extend(fetch(4, 7, &first));
        script.extend(fetch(5, 8, &second));
        script.extend(fetch(6, 9, &third));
        script.extend(b"a7 OK LOGOUT\r\n");
        let said = Rc::new(RefCell::new(vec![]));
        let server = FakeServer { script, said: said.clone() };
        let text = sync(&conn, &hub, &server, &c, "secret", 1_798_588_800).unwrap();
        assert_eq!(text, "3 new messages, 2 filed on jobs.");
        let spoken = String::from_utf8(said.borrow().clone()).unwrap();
        assert!(spoken.contains("a1 LOGIN \"orders@example.com\" \"secret\"") && spoken.contains("SEARCH SINCE 30-Nov-2026") && spoken.contains("BODY.PEEK[]"));
        let filed = on_job(&conn, &hub, 2).unwrap();
        assert_eq!(filed[0].subject, "Ship date");
        assert_eq!(filed[0].matched_by, "INV-0002-P1 in the message");
        assert_eq!(on_job(&conn, &hub, 1).unwrap()[0].matched_by, "INV-0001 in the subject");
        let unfiled = list(&conn, &hub, true, "").unwrap();
        assert_eq!(unfiled.len(), 1);
        assign(&conn, &hub, unfiled[0].id, Some(1), "SYNTHETIC Owner").unwrap();
        assert!(list(&conn, &hub, true, "").unwrap().is_empty());
        assert_eq!(list(&conn, &hub, false, "monday").unwrap().len(), 1);
        // The next sync asks only for newer mail.
        let server = FakeServer { script: b"* OK ready\r\na1 OK\r\na2 OK\r\n* SEARCH 9\r\na3 OK\r\na4 OK\r\n".to_vec(), said: said.clone() };
        assert_eq!(sync(&conn, &hub, &server, &c, "secret", 1_798_588_900).unwrap(), "0 new messages, 0 filed on jobs.");
        assert!(String::from_utf8(said.borrow().clone()).unwrap().contains("UID SEARCH UID 10:*"));
    }

    #[test]
    fn a_number_inside_a_longer_number_does_not_match() {
        assert!(names("Re: INV-0001 proof", "INV-0001"));
        assert!(!names("Re: INV-0001-F1 proof", "INV-0001"));
        assert!(!names("XINV-0001", "INV-0001"));
    }

    struct FakeSmtp(RefCell<Vec<String>>);
    impl SmtpSend for FakeSmtp {
        fn send(&self, _settings: &Settings, password: &str, message: &lettre::Message) -> Result<(), String> {
            assert_eq!(password, "secret");
            self.0.borrow_mut().push(String::from_utf8_lossy(&message.formatted()).into_owned());
            Ok(())
        }
    }

    #[test]
    fn mail_sent_from_a_job_carries_its_files_and_stays_on_the_job() {
        let conn = test_db();
        let hub = FakeHub { invoices: vec![invoice(1, "INV-0001", vec![line("SYNTHETIC tee", 24.0, 5.0, 12.0)])], ..FakeHub::default() };
        let c_id = crate::connect::save(&conn, None, "email", "Titan", &settings(), "o", 1).unwrap();
        let c = crate::connect::get(&conn, c_id).unwrap();
        let smtp = FakeSmtp(RefCell::new(vec![]));
        let bad = Outgoing { to: "not an address".to_owned(), subject: "x".to_owned(), ..Default::default() };
        assert!(send(&conn, &smtp, &c, "secret", "SYNTHETIC Owner", &bad, Some(1), 5).unwrap_err().contains("not an email address"));
        let out = Outgoing {
            to: "buyer@example.com".to_owned(),
            cc: String::new(),
            subject: "Invoice INV-0001".to_owned(),
            body: "Thank you.".to_owned(),
            attachments: vec![Attachment { name: "INV-0001.pdf".to_owned(), mime: "application/pdf".to_owned(), data: "JVBERi0xLjQK".to_owned() }],
        };
        send(&conn, &smtp, &c, "secret", "SYNTHETIC Owner", &out, Some(1), 5).unwrap();
        let sent = &smtp.0.borrow()[0];
        assert!(sent.contains("Subject: Invoice INV-0001") && sent.contains("INV-0001.pdf") && sent.contains("orders@example.com"));
        let kept = on_job(&conn, &hub, 1).unwrap();
        assert_eq!((kept[0].direction.as_str(), kept[0].attachments.as_str()), ("out", "INV-0001.pdf"));
    }
}
