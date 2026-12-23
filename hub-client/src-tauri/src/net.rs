//! Outbound calls to her connected apps (Stripe, Square, UPS). A trait so tests stand in each
//! service. Only https, only to the service's own address, 30 second timeout.

use std::time::Duration;

pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

#[derive(Debug)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

pub trait Net {
    fn send(&self, request: &Request) -> Result<Response, String>;
}

pub struct Live;

impl Net for Live {
    fn send(&self, request: &Request) -> Result<Response, String> {
        if !request.url.starts_with("https://") {
            return Err("Connections only call https addresses.".to_owned());
        }
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
        let mut call = agent.request(request.method, &request.url);
        for (name, value) in &request.headers {
            call = call.set(name, value);
        }
        let result = match &request.body {
            Some(body) => call.send_string(body),
            None => call.call(),
        };
        match result {
            Ok(response) => {
                let status = response.status();
                let body = response.into_string().map_err(|error| error.to_string())?;
                Ok(Response { status, body })
            }
            Err(ureq::Error::Status(status, response)) => Ok(Response { status, body: response.into_string().unwrap_or_default() }),
            Err(error) => Err(format!("Could not reach {}. Check the internet connection. ({error})", host(&request.url))),
        }
    }
}

pub fn host(url: &str) -> &str {
    url.trim_start_matches("https://").split('/').next().unwrap_or(url)
}

/// Percent-encodes one value for a URL query or a form body.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn get(url: String, headers: Vec<(String, String)>) -> Request {
    Request { method: "GET", url, headers, body: None }
}

/// Days since 1970 as YYYY-MM-DD, from unix seconds.
pub fn day_of(seconds: i64) -> String {
    crate::production::today(seconds)
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::RefCell;

    /// Answers each call with the first reply whose url fragment it contains, and keeps the calls.
    pub struct FakeNet {
        pub replies: Vec<(&'static str, u16, String)>,
        pub calls: RefCell<Vec<(String, Vec<(String, String)>, Option<String>)>>,
    }

    impl FakeNet {
        pub fn new(replies: Vec<(&'static str, u16, String)>) -> Self {
            Self { replies, calls: RefCell::new(vec![]) }
        }
    }

    impl Net for FakeNet {
        fn send(&self, request: &Request) -> Result<Response, String> {
            self.calls.borrow_mut().push((request.url.clone(), request.headers.clone(), request.body.clone()));
            self.replies
                .iter()
                .find(|(fragment, _, _)| request.url.contains(fragment))
                .map(|(_, status, body)| Response { status: *status, body: body.clone() })
                .ok_or_else(|| format!("no fake reply for {}", request.url))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_encoded_for_a_query() {
        assert_eq!(encode("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
        assert_eq!(host("https://api.stripe.com/v1/charges?x=1"), "api.stripe.com");
    }

    #[test]
    fn only_https_is_called() {
        assert!(Live.send(&get("http://example.com".to_owned(), vec![])).unwrap_err().contains("https"));
    }
}
