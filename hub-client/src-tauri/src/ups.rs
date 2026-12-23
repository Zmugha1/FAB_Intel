//! UPS tracking on deliveries. Her free UPS developer app gives a Client ID and Client Secret; the
//! secret is a Hub secret. Each sync signs in for a short-lived token and asks for the status of
//! every UPS tracking number (1Z...) on a delivery that is not delivered yet. Only tracking numbers
//! go to UPS. Charges still come from the Billing Center export (shipping.rs).

use base64::Engine;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};

use crate::cmd::Ctx;
use crate::connect::{Conn, Settings};
use crate::net::{encode, Net, Request};

const TOKEN_URL: &str = "https://onlinetools.ups.com/security/v1/oauth/token";
const TRACK_URL: &str = "https://onlinetools.ups.com/api/track/v1/details/";
const MAX_PER_SYNC: i64 = 60;
const LOOK_BACK_DAYS: i64 = 60;

pub fn token(net: &dyn Net, settings: &Settings, secret: &str) -> Result<String, String> {
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", settings.client_id.trim(), secret.trim()));
    let response = net.send(&Request {
        method: "POST",
        url: TOKEN_URL.to_owned(),
        headers: vec![
            ("Authorization".to_owned(), format!("Basic {basic}")),
            ("Content-Type".to_owned(), "application/x-www-form-urlencoded".to_owned()),
            ("x-merchant-id".to_owned(), settings.account.trim().to_uppercase()),
        ],
        body: Some("grant_type=client_credentials".to_owned()),
    })?;
    if response.status != 200 {
        return Err(format!("UPS did not accept the Client ID and Secret (answer {}). Check them in your UPS developer app.", response.status));
    }
    let value: Value = serde_json::from_str(&response.body).map_err(|_| "UPS sent an answer that is not a token.".to_owned())?;
    value["access_token"].as_str().map(str::to_owned).ok_or_else(|| "UPS sent no token.".to_owned())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub tracking: String,
    pub status: String,
    pub delivered: bool,
    pub delivered_on: String,
    pub last_activity: String,
    pub checked_at: i64,
}

fn yyyymmdd(text: &str) -> String {
    if text.len() == 8 && text.chars().all(|c| c.is_ascii_digit()) {
        format!("{}-{}-{}", &text[..4], &text[4..6], &text[6..])
    } else {
        text.to_owned()
    }
}

/// Reads one tracking answer.
pub fn read(tracking: &str, body: &str, now: i64) -> Status {
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let shipment = &value["trackResponse"]["shipment"][0];
    if let Some(warning) = shipment["warnings"][0]["message"].as_str() {
        return Status { tracking: tracking.to_owned(), status: warning.to_owned(), checked_at: now, ..Default::default() };
    }
    let package = &shipment["package"][0];
    let status = package["currentStatus"]["description"].as_str().unwrap_or("No status yet").trim().to_owned();
    let code = package["currentStatus"]["code"].as_str().unwrap_or_default();
    let delivered_on = package["deliveryDate"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["type"] == "DEL")
        .and_then(|d| d["date"].as_str())
        .map(yyyymmdd)
        .unwrap_or_default();
    let activity = &package["activity"][0];
    let place = [activity["location"]["address"]["city"].as_str().unwrap_or_default(), activity["location"]["address"]["stateProvince"].as_str().unwrap_or_default()]
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    let last_activity = [activity["status"]["description"].as_str().unwrap_or_default().trim().to_owned(), place, yyyymmdd(activity["date"].as_str().unwrap_or_default())]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    Status { tracking: tracking.to_owned(), delivered: code == "011" || !delivered_on.is_empty() && status.to_lowercase().contains("delivered"), status, delivered_on, last_activity, checked_at: now }
}

fn save(conn: &Connection, status: &Status) -> Result<(), String> {
    conn.execute(
        "INSERT INTO ext_fab_tracking (tracking, status, delivered, delivered_on, last_activity, checked_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(tracking) DO UPDATE SET status = ?2, delivered = ?3, delivered_on = ?4, last_activity = ?5, checked_at = ?6",
        params![status.tracking, status.status, status.delivered as i64, status.delivered_on, status.last_activity, status.checked_at],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// UPS numbers on deliveries from the last 60 days that are not delivered yet.
fn to_check(conn: &Connection, now: i64) -> Result<Vec<String>, String> {
    let from = crate::production::today(now - LOOK_BACK_DAYS * 86_400);
    let mut statement = conn
        .prepare(
            "SELECT DISTINCT UPPER(TRIM(d.tracking)) FROM ext_fab_delivery d LEFT JOIN ext_fab_tracking t ON t.tracking = UPPER(TRIM(d.tracking))
             WHERE UPPER(TRIM(d.tracking)) LIKE '1Z%' AND d.delivered_on >= ?1 AND COALESCE(t.delivered, 0) = 0 ORDER BY d.id DESC LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement.query_map(params![from, MAX_PER_SYNC], |r| r.get(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<String>, _>>().map_err(|e| e.to_string())
}

pub fn sync(conn: &Connection, net: &dyn Net, c: &Conn, secret: &str, now: i64) -> Result<String, String> {
    let numbers = to_check(conn, now)?;
    if numbers.is_empty() {
        return Ok("No UPS deliveries to check.".to_owned());
    }
    let token = token(net, &c.settings, secret)?;
    let (mut checked, mut delivered) = (0, 0);
    for (n, tracking) in numbers.iter().enumerate() {
        let response = net.send(&Request {
            method: "GET",
            url: format!("{TRACK_URL}{}?locale=en_US&returnSignature=false", encode(tracking)),
            headers: vec![
                ("Authorization".to_owned(), format!("Bearer {token}")),
                ("transId".to_owned(), format!("fab{now}{n}")),
                ("transactionSrc".to_owned(), "FABIntel".to_owned()),
            ],
            body: None,
        })?;
        if response.status == 401 || response.status == 403 {
            return Err("UPS refused the tracking request. Check that the UPS developer app has the Tracking product added.".to_owned());
        }
        let status = read(tracking, &response.body, now);
        delivered += status.delivered as usize;
        save(conn, &status)?;
        checked += 1;
    }
    Ok(format!("{checked} UPS packages checked, {delivered} delivered."))
}

pub fn statuses(conn: &Connection) -> Result<Vec<Status>, String> {
    let mut statement = conn.prepare("SELECT tracking, status, delivered, delivered_on, last_activity, checked_at FROM ext_fab_tracking").map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([], |r| Ok(Status { tracking: r.get(0)?, status: r.get(1)?, delivered: r.get::<_, i64>(2)? == 1, delivered_on: r.get(3)?, last_activity: r.get(4)?, checked_at: r.get(5)? }))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// Tracking status for the Production and UPS Shipping pages. Anyone on those pages sees it.
pub fn run_statuses(ctx: &Ctx, _input: &Value) -> Result<Value, String> {
    Ok(json!({ "tracking": statuses(ctx.conn)? }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::test_db;
    use crate::net::fake::FakeNet;

    fn answer() -> String {
        json!({ "trackResponse": { "shipment": [ { "package": [ {
            "currentStatus": { "description": "Delivered ", "code": "011" },
            "deliveryDate": [ { "type": "DEL", "date": "20261221" } ],
            "activity": [ { "location": { "address": { "city": "SPRINGFIELD", "stateProvince": "WI" } }, "status": { "description": "DELIVERED " }, "date": "20261221", "time": "143000" } ]
        } ] } ] } })
        .to_string()
    }

    #[test]
    fn open_ups_deliveries_are_checked_and_delivered_ones_are_not_asked_again() {
        let conn = test_db();
        for (n, tracking) in ["1z999aa10123456784", "FEDEX123", ""].iter().enumerate() {
            conn.execute("INSERT INTO ext_fab_delivery (number, invoice_id, delivered_on, how, tracking, recorded_at) VALUES (?1, 1, '2026-12-20', 'ship', ?2, 1)", params![format!("D-{n}"), tracking]).unwrap();
        }
        let settings = Settings { client_id: "CLIENTID1234".to_owned(), account: "a1b2c3".to_owned(), ..Default::default() };
        let id = crate::connect::save(&conn, None, "ups", "UPS", &settings, "o", 1).unwrap();
        let c = crate::connect::get(&conn, id).unwrap();
        let net = FakeNet::new(vec![("oauth/token", 200, json!({ "access_token": "tok" }).to_string()), ("track/v1/details/1Z999AA10123456784", 200, answer())]);
        assert_eq!(sync(&conn, &net, &c, "secret", 1_798_588_800).unwrap(), "1 UPS packages checked, 1 delivered.");
        let calls = net.calls.borrow();
        assert_eq!(calls.len(), 2, "only the UPS number is asked about");
        assert!(calls[0].1.iter().any(|(k, v)| k == "x-merchant-id" && v == "A1B2C3"));
        assert!(calls[0].1.iter().any(|(k, v)| k == "Authorization" && v.starts_with("Basic ")));
        assert!(calls[1].1.iter().any(|(k, v)| k == "Authorization" && v == "Bearer tok"));
        drop(calls);
        let status = &statuses(&conn).unwrap()[0];
        assert_eq!((status.status.as_str(), status.delivered, status.delivered_on.as_str()), ("Delivered", true, "2026-12-21"));
        assert_eq!(status.last_activity, "DELIVERED, SPRINGFIELD, WI, 2026-12-21");
        assert_eq!(sync(&conn, &net, &c, "secret", 1_798_588_900).unwrap(), "No UPS deliveries to check.");
    }

    #[test]
    fn an_unknown_number_and_a_bad_secret_say_so() {
        let unknown = json!({ "trackResponse": { "shipment": [ { "warnings": [ { "message": "Tracking Information Not Found" } ] } ] } }).to_string();
        assert_eq!(read("1Z1", &unknown, 1).status, "Tracking Information Not Found");
        let net = FakeNet::new(vec![("oauth/token", 401, "{}".to_owned())]);
        let settings = Settings { client_id: "CLIENTID1234".to_owned(), account: "A1B2C3".to_owned(), ..Default::default() };
        assert!(token(&net, &settings, "bad").unwrap_err().contains("did not accept"));
    }
}
