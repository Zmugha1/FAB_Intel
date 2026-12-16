//! Money in cents, and the quote line shape the Hub's quote editor takes (contract 5f).

use serde::{Deserialize, Serialize};

pub fn cents(dollars: f64) -> i64 {
    (dollars * 100.0).round() as i64
}

pub fn dollars(cents: i64) -> f64 {
    cents as f64 / 100.0
}

/// One quote line, in dollars. The Hub sums and stores it in cents.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub kind: String,
    pub qty: f64,
    pub unit_cost: f64,
    pub unit_price: f64,
    #[serde(default = "yes")]
    pub taxable: bool,
}

fn yes() -> bool {
    true
}

/// An in-memory database with every FAB table, for tests.
#[cfg(test)]
pub fn test_db() -> rusqlite::Connection {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    for migration in crate::migrations() {
        conn.execute_batch(migration.sql).unwrap();
    }
    conn
}
