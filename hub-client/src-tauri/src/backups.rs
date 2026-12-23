//! The Backups page (owner only). Backups run twice a day from the installer's schedule and seal
//! the three databases, the install key and the setup with the owner's backup password. Here she
//! sees each run, runs one now, and sets a new backup password when the old one is lost. Backups
//! made before a new password keep the old one; the page marks them.

use serde_json::{json, Value};

use crate::cmd::{arg, Ctx};

/// How many backups the folder keeps, the same number the installer's schedule uses.
pub const KEEP: usize = 14;

/// A run made before the password was last changed opens only with the old password.
pub fn old_password(run_at: i64, password_set_at: Option<i64>) -> bool {
    password_set_at.is_some_and(|set| run_at < set)
}

pub fn board(ctx: &Ctx) -> Result<Value, String> {
    let (runs, set_at, has_password) = ctx.backup_runs(30)?;
    let last_good = runs.iter().find(|run| run.ok).map(|run| run.at);
    let rows: Vec<Value> = runs
        .iter()
        .map(|run| {
            json!({
                "at": run.at,
                "ok": run.ok,
                "file": run.file,
                "kb": run.bytes / 1024,
                "message": run.message,
                "oldPassword": run.ok && old_password(run.at, set_at),
            })
        })
        .collect();
    Ok(json!({
        "runs": rows,
        "lastGood": last_good,
        "passwordSetAt": set_at,
        "hasPassword": has_password,
        "folderSet": runs.iter().any(|run| !run.folder.is_empty()),
        "keep": KEEP,
    }))
}

pub fn run_board(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    crate::connect::require_owner(ctx)?;
    board(ctx)
}

pub fn run_now(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    crate::connect::require_owner(ctx)?;
    let run = ctx.backup_now(KEEP)?;
    let mut out = board(ctx)?;
    out["result"] = json!({ "ok": run.ok, "text": if run.ok { format!("Backup made: {}.", run.file) } else { format!("The backup did not finish. {}", run.message) } });
    Ok(out)
}

/// Sets a new backup password and makes a fresh backup with it straight away.
pub fn run_password(ctx: &Ctx, input: &Value) -> Result<Value, String> {
    crate::connect::require_owner(ctx)?;
    let password: String = arg(input, "password")?;
    let again: String = arg(input, "again")?;
    if password != again {
        return Err("The two passwords are not the same.".to_owned());
    }
    ctx.set_backup_password(&password)?;
    let text = match ctx.backup_now(KEEP) {
        Ok(run) if run.ok => "New backup password saved, and a fresh backup made with it. Write the new password down and keep it away from this computer.".to_owned(),
        Ok(run) => format!("New backup password saved. The fresh backup did not finish: {}", run.message),
        Err(error) => format!("New backup password saved. {error}"),
    };
    let mut out = board(ctx)?;
    out["result"] = json!({ "ok": true, "text": text });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_before_a_new_password_are_marked() {
        assert!(!old_password(100, None));
        assert!(old_password(100, Some(200)));
        assert!(!old_password(300, Some(200)));
    }
}
