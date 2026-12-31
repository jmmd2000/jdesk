//! The wall clock. Only the program reads it: the libraries take the time as a parameter.

use time::OffsetDateTime;

/// The time now, in UTC milliseconds since 1970.
pub fn now_milliseconds() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

/// The time now, written as `2026-12-31T23:59:59Z`.
pub fn now_text() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        now.date(),
        now.hour(),
        now.minute(),
        now.second()
    )
}
