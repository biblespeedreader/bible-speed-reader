//! Fetching today's licensed reading from the relay(s). Mirrors `fetchDaily` in tools/serve.js.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::{Error, Response, Tor};

const MAX_RESPONSE: usize = 1024 * 1024;
const MAX_VERSES: usize = 500;

/// Anything that can GET a URL (the Tor client in production, a fake in tests).
pub trait Getter {
    fn get(&self, url: &str) -> impl std::future::Future<Output = Result<Response, Error>> + Send;
}

impl Getter for Tor {
    async fn get(&self, url: &str) -> Result<Response, Error> {
        Tor::get(self, url, MAX_RESPONSE, Duration::from_secs(90)).await
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum DailyError {
    #[error("No relay is configured for daily readings.")]
    NoRelay,
    #[error("Tor is not running, so nothing was sent. {0}")]
    TorUnavailable(String),
    #[error("Could not reach a relay through Tor ({0}).")]
    Unreachable(String),
    #[error("Unknown translation.")]
    UnknownTranslation,
}

/// UTC calendar date "YYYY-MM-DD" (civil-from-days, no time-zone database needed).
pub fn utc_date(t: SystemTime) -> String {
    let days = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Try each relay in order; return the first valid reading for `today`.
pub async fn fetch_daily<G: Getter>(g: &G, relays: &[String], translation: &str, today: &str) -> Result<Value, DailyError> {
    if translation.is_empty() || !translation.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
        return Err(DailyError::UnknownTranslation);
    }
    if relays.is_empty() {
        return Err(DailyError::NoRelay);
    }
    let mut last = String::from("unavailable");
    for relay in relays {
        let url = format!("{}/v1/daily/{translation}", relay.trim_end_matches('/'));
        let res = match g.get(&url).await {
            Ok(r) => r,
            Err(Error::TorUnavailable(m)) => return Err(DailyError::TorUnavailable(m)),
            Err(e) => { last = e.to_string(); continue; }
        };
        if res.status != 200 {
            last = format!("relay answered {}", res.status);
            continue;
        }
        match serde_json::from_slice::<Value>(&res.body) {
            Ok(body) if valid_reading(&body, today) => return Ok(body),
            _ => last = "relay sent an unexpected reply".into(),
        }
    }
    Err(DailyError::Unreachable(last))
}

fn valid_reading(b: &Value, today: &str) -> bool {
    let Some(verses) = b["verses"].as_array() else { return false };
    b["date"] == today
        && !verses.is_empty()
        && verses.len() <= MAX_VERSES
        && verses.iter().all(|v| v["v"].as_u64().is_some_and(|n| (1..=300).contains(&n)) && v["text"].is_string())
        && b["reading"]["book"].as_str().is_some_and(bsr_core::books::is_book)
        && b["reading"]["chapter"].as_u64().is_some_and(|c| (1..=150).contains(&c))
        && b["reading"]["from"].as_u64().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        asked: Mutex<Vec<String>>,
        answer: fn(&str) -> Result<Response, Error>,
    }
    impl Getter for Fake {
        async fn get(&self, url: &str) -> Result<Response, Error> {
            self.asked.lock().unwrap().push(url.into());
            (self.answer)(url)
        }
    }
    fn ok(body: &str) -> Result<Response, Error> {
        Ok(Response { status: 200, headers: vec![], body: body.as_bytes().to_vec() })
    }
    const GOOD: &str = r#"{"date":"2026-11-23","verses":[{"v":1,"text":"x"}],"reading":{"book":"2KI","chapter":14,"from":1,"to":1}}"#;

    #[test]
    fn utc_dates() {
        assert_eq!(utc_date(UNIX_EPOCH), "1970-01-01");
        assert_eq!(utc_date(UNIX_EPOCH + Duration::from_secs(1_795_398_358)), "2026-11-23");
        assert_eq!(utc_date(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29");
    }

    #[tokio::test]
    async fn tries_relays_in_order() {
        let f = Fake { asked: Mutex::new(vec![]), answer: |u| if u.starts_with("https://a") { Err(Error::Timeout) } else { ok(GOOD) } };
        let r = fetch_daily(&f, &["https://a.example/".into(), "http://b.onion".into()], "demo", "2026-11-23").await.unwrap();
        assert_eq!(r["reading"]["book"], "2KI");
        assert_eq!(*f.asked.lock().unwrap(), vec!["https://a.example/v1/daily/demo", "http://b.onion/v1/daily/demo"]);
    }

    #[tokio::test]
    async fn fails_closed_and_validates() {
        let down = Fake { asked: Mutex::new(vec![]), answer: |_| Err(Error::TorUnavailable("no consensus".into())) };
        assert!(matches!(fetch_daily(&down, &["https://a".into(), "https://b".into()], "demo", "2026-11-23").await, Err(DailyError::TorUnavailable(_))));
        assert_eq!(down.asked.lock().unwrap().len(), 1, "stops at the first Tor failure");

        let stale = Fake { asked: Mutex::new(vec![]), answer: |_| ok(&GOOD.replace("2026-11-23", "2026-01-01")) };
        assert!(matches!(fetch_daily(&stale, &["https://a".into()], "demo", "2026-11-23").await, Err(DailyError::Unreachable(_))));
        let huge = Fake { asked: Mutex::new(vec![]), answer: |_| {
            let verses: Vec<String> = (1..=501).map(|i| format!(r#"{{"v":{},"text":"x"}}"#, 1 + i % 300)).collect();
            ok(&GOOD.replace(r#"[{"v":1,"text":"x"}]"#, &format!("[{}]", verses.join(","))))
        } };
        assert!(fetch_daily(&huge, &["https://a".into()], "demo", "2026-11-23").await.is_err());
        assert_eq!(fetch_daily(&stale, &[], "demo", "x").await, Err(DailyError::NoRelay));
        assert_eq!(fetch_daily(&stale, &["https://a".into()], "../etc", "x").await, Err(DailyError::UnknownTranslation));
    }
}
