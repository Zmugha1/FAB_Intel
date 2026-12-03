//! My FAB Intel: the owner's STZ answers, read from her answers file on this computer.
//! The file is client data. It never goes in the repo. The default place is
//! Documents\FAB_Intel_private\fab_intel_answers.toml; the owner can point elsewhere.

use std::path::PathBuf;

use rusqlite::Connection;
use serde_json::Value;

pub const SETTING: &str = "answers_path";

/// Where the answers file is: the saved setting, or the default place.
pub fn path(conn: &Connection) -> PathBuf {
    if let Ok(Some(saved)) = crate::settings::get_raw(conn, SETTING) {
        if !saved.trim().is_empty() {
            return PathBuf::from(saved.trim());
        }
    }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    PathBuf::from(home).join("Documents").join("FAB_Intel_private").join("fab_intel_answers.toml")
}

/// The answers file as JSON, with the path it came from.
pub fn read(conn: &Connection) -> Result<Value, String> {
    let file = path(conn);
    let text = std::fs::read_to_string(&file)
        .map_err(|_| format!("No answers file at {}. Put fab_intel_answers.toml there, or set its place on this page.", file.display()))?;
    parse(&text, &file.display().to_string())
}

pub fn parse(text: &str, from: &str) -> Result<Value, String> {
    let value: toml::Value = toml::from_str(text).map_err(|e| format!("The answers file could not be read. {e}"))?;
    let mut json = serde_json::to_value(value).map_err(|e| e.to_string())?;
    json["path"] = Value::String(from.to_owned());
    Ok(json)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_answers_file_is_read_as_json_with_its_path() {
        let text = "[meta]\nclient_name = \"SYNTHETIC\"\n\n[[task]]\nid = \"task.x\"\nincidents = \"learn from logs\"\n\n[[answer]]\nquestion = \"L1.1\"\nprobe = 0\nstatus = \"hers\"\ntext = '''SYNTHETIC words'''\n";
        let json = super::parse(text, "C:/x.toml").unwrap();
        assert_eq!(json["meta"]["client_name"], "SYNTHETIC");
        assert_eq!(json["answer"][0]["text"], "SYNTHETIC words");
        assert_eq!(json["path"], "C:/x.toml");
        assert!(super::parse("not = [toml", "x").is_err());
    }
}
