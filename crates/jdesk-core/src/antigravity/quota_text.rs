//! Reads the text that Antigravity's `/usage` prints. Its part about the plan looks like this:
//!
//! ```text
//! ### Quota
//! - **Gemini Models**
//!   - Weekly Limit Remaining: 97% (resets 2030-01-07 00:42 GMT)
//! ```

use crate::quota::{MeterNews, milliseconds};

/// The meters in the text. `None` when it holds no limit that can be read.
pub fn read_quota_text(text: &str) -> Option<Vec<MeterNews>> {
    let mut meters = Vec::new();
    let mut pool = None;
    let mut in_quota = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(heading) = line.strip_prefix('#') {
            in_quota = heading.trim_start_matches('#').trim() == "Quota";
            continue;
        }
        if !in_quota {
            continue;
        }
        if let Some(name) = read_pool_name(line) {
            pool = Some(name);
        } else if let Some(pool) = pool {
            meters.extend(read_meter(pool, line));
        }
    }
    (!meters.is_empty()).then_some(meters)
}

fn read_pool_name(line: &str) -> Option<&str> {
    line.strip_prefix("- **")?.strip_suffix("**")
}

/// Reads a line such as `- Weekly Limit Remaining: 97% (resets 2030-01-07 00:42 GMT)`.
fn read_meter(pool: &str, line: &str) -> Option<MeterNews> {
    let (name, rest) = line.strip_prefix("- ")?.split_once(" Remaining: ")?;
    let (percent, rest) = rest.split_once('%')?;
    let remaining: f64 = percent.parse().ok()?;
    if !(0.0..=100.0).contains(&remaining) {
        return None;
    }
    Some(MeterNews {
        pool: pool.to_string(),
        meter: name.to_string(),
        label: name.to_string(),
        window: window_of(name).map(str::to_string),
        used_percent: Some(100.0 - remaining),
        resets_at: read_reset_time(rest.trim()),
        state: None,
    })
}

/// The text gives no length, only the name of the limit.
fn window_of(name: &str) -> Option<&'static str> {
    match name {
        "Five Hour Limit" => Some("PT5H"),
        "Weekly Limit" => Some("P7D"),
        _ => None,
    }
}

/// Reads a time such as `(resets 2030-01-07 00:42 GMT)`, in UTC milliseconds.
fn read_reset_time(text: &str) -> Option<i64> {
    let time = text.strip_prefix("(resets ")?.strip_suffix(" GMT)")?;
    let (date, clock) = time.split_once(' ')?;
    milliseconds(&format!("{date}T{clock}:00Z"))
}
