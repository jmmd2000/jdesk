//! The clocks. Only the program reads them: the libraries take the time as a parameter.

use std::sync::OnceLock;
use std::time::Instant;

use jdesk_core::chat::{Clocks, SteadyTime, WallTime};
use time::OffsetDateTime;

/// The time now on both clocks. The steady one counts from the first call.
pub fn now() -> Clocks {
    static START: OnceLock<Instant> = OnceLock::new();
    let steady = START.get_or_init(Instant::now).elapsed().as_millis();
    Clocks {
        steady: SteadyTime(i64::try_from(steady).unwrap_or(i64::MAX)),
        wall: WallTime(now_milliseconds()),
    }
}

/// The time now, in UTC milliseconds since 1970.
pub fn now_milliseconds() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

/// The time now, written as `2026-12-31T23:59:59Z`.
pub fn now_text() -> String {
    text_of(now_milliseconds())
}

/// A time in UTC milliseconds since 1970, written as `now_text` does. A time that no calendar has gives `no time`.
pub fn text_of(milliseconds: i64) -> String {
    let Ok(now) = OffsetDateTime::from_unix_timestamp(milliseconds.div_euclid(1000)) else {
        return "no time".to_string();
    };
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        now.date(),
        now.hour(),
        now.minute(),
        now.second()
    )
}
