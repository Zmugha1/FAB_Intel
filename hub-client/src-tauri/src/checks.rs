//! Install day checks: the steps from the install list that FAB Intel can see for itself, each
//! passed or not with what is missing. The policy, the passwords and the network are checked by
//! the install script. Owner only, on the Connections page.

use rusqlite::Connection;
use serde::Serialize;
use serde_json::{json, Value};

use crate::cmd::Ctx;
use crate::connect::{list, require_owner, Conn};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub step: &'static str,
    pub ok: bool,
    pub detail: String,
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0)
}

fn connected(conns: &[Conn], test: impl Fn(&Conn) -> bool) -> (usize, usize) {
    let matching: Vec<&Conn> = conns.iter().filter(|c| test(c)).collect();
    (matching.len(), matching.iter().filter(|c| c.last_ok && c.last_run.is_some()).count())
}

fn line(step: &'static str, ok: bool, yes: String, no: &str) -> Check {
    Check { step, ok, detail: if ok { yes } else { no.to_owned() } }
}

/// Checks from what is stored. `openai_key` and `letterheads` come from the Hub.
pub fn checks(conn: &Connection, openai_key: bool, letterheads: (usize, usize), backup_ok_at: Option<i64>, now: i64) -> Vec<Check> {
    let conns = list(conn).unwrap_or_default();
    let titan = connected(&conns, |c| c.kind == "email" && c.settings.imap_host.contains("titan"));
    let gmail = connected(&conns, |c| c.kind == "email" && c.settings.imap_host.contains("gmail"));
    let stripe = connected(&conns, |c| c.kind == "stripe");
    let square = connected(&conns, |c| c.kind == "square");
    let ups = connected(&conns, |c| c.kind == "ups");
    let folders = connected(&conns, |c| c.kind == "folder");
    let pos = count(conn, "SELECT COUNT(*) FROM ext_fab_po_history");
    let jobs = count(conn, "SELECT COUNT(*) FROM ext_fab_job_history");
    let vendors = count(conn, "SELECT COUNT(*) FROM ext_fab_vendor");
    let fresh_backup = backup_ok_at.is_some_and(|at| now - at < 2 * 86_400);
    vec![
        line("OpenAI key", openai_key, "Saved.".to_owned(), "Paste your OpenAI key on Import and OpenAI."),
        line("Titan email", titan.1 > 0, "Connected and tested.".to_owned(), "Add your Titan email on Connections and press Test."),
        line("Gmail", gmail.1 > 0, format!("{} connected and tested.", gmail.1), "Add each Gmail with an app password and press Test."),
        line("Stripe", stripe.1 > 0, format!("{} of {} connected and tested.", stripe.1, stripe.0), "Add each Stripe account with a restricted key and press Test."),
        line("Square", square.0 == 0 || square.1 > 0, if square.0 == 0 { "Not used.".to_owned() } else { "Connected and tested.".to_owned() }, "Press Test on Square, or remove it if you do not use it."),
        line("UPS tracking", ups.1 > 0, "Connected and tested.".to_owned(), "Add your UPS developer app on Connections and press Test."),
        line("Drive folders", folders.1 > 0, format!("{} folders watched.", folders.1), "Add your Google Drive folder on Connections and press Test."),
        line("Past purchase orders", pos > 0, format!("{pos} imported."), "Import your PO sheet on Purchase Orders."),
        line("Letterheads", letterheads.0 > 0 && letterheads.1 == letterheads.0, format!("All {} businesses have one.", letterheads.0), "Upload a letterhead for each business on Contacts and Clients."),
        line("Job costs and vendors", jobs > 0 && vendors > 0, format!("{jobs} jobs and {vendors} vendors."), "Import FAB-Job_Costs on Job Cost Tracker and your vendor sheet on Vendors."),
        line("Backups", fresh_backup, "Last backup worked within 2 days.".to_owned(), "No backup in the last 2 days. Check the backup folder and the backup password."),
    ]
}

pub fn run_checks(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    require_owner(ctx)?;
    let key = ctx.secret_status(crate::importer::SECRET)?.stored;
    let businesses = ctx.businesses().unwrap_or_default();
    let letterheads = (businesses.len(), businesses.iter().filter(|b| b.has_letterhead).count());
    let (_, good) = ctx.last_backup()?;
    let list = checks(ctx.conn, key, letterheads, good, ctx.now);
    let done = list.iter().filter(|c| c.ok).count();
    Ok(json!({ "checks": list, "done": done, "total": list.len() }))
}

/// The backup line for the Morning Brief: None when backups are fine.
pub fn backup_warning(last: Option<&hub_app_lib::extension::ExtBackupRun>, good: Option<i64>, now: i64) -> Option<(String, String)> {
    match (last, good) {
        (None, _) => Some(("Backups are not set up".to_owned(), "Dr. Data sets the backup folder and password at install.".to_owned())),
        (Some(run), _) if !run.ok => Some(("The last backup did not work".to_owned(), run.message.clone())),
        (_, Some(at)) if now - at > 2 * 86_400 => Some(("No backup in over 2 days".to_owned(), "Check that Google Drive for desktop is running on the office computer.".to_owned())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::test_db;

    #[test]
    fn install_checks_say_what_is_missing_and_pass_when_done() {
        let conn = test_db();
        let now = 1_798_588_800;
        let before = checks(&conn, false, (3, 0), None, now);
        assert_eq!(before.len(), 11);
        assert_eq!(before.iter().filter(|c| c.ok).count(), 1, "only Square passes, as not used");
        assert!(before[0].detail.contains("OpenAI"));
        let titan = crate::connect::Settings { address: "o@example.com".to_owned(), imap_host: "imap.titan.email".to_owned(), imap_port: 993, smtp_host: "smtp.titan.email".to_owned(), smtp_port: 465, ..Default::default() };
        let id = crate::connect::save(&conn, None, "email", "Titan", &titan, "o", 1).unwrap();
        crate::connect::note(&conn, id, true, "Test passed.", 2).unwrap();
        let after = checks(&conn, true, (3, 3), Some(now - 3600), now);
        let ok: Vec<&str> = after.iter().filter(|c| c.ok).map(|c| c.step).collect();
        assert_eq!(ok, vec!["OpenAI key", "Titan email", "Square", "Letterheads", "Backups"]);
    }

    #[test]
    fn the_brief_warns_when_backups_stop() {
        let now = 1_798_588_800;
        assert!(backup_warning(None, None, now).unwrap().0.contains("not set up"));
        let failed = hub_app_lib::extension::ExtBackupRun { at: now, ok: false, folder: "G:".to_owned(), file: String::new(), bytes: 0, message: "The backup folder is not there.".to_owned() };
        assert_eq!(backup_warning(Some(&failed), Some(now - 100), now).unwrap().1, "The backup folder is not there.");
        let good = hub_app_lib::extension::ExtBackupRun { ok: true, message: "Backed up.".to_owned(), ..failed.clone() };
        assert!(backup_warning(Some(&good), Some(now - 3 * 86_400), now).is_some());
        assert!(backup_warning(Some(&good), Some(now - 3600), now).is_none());
    }
}
