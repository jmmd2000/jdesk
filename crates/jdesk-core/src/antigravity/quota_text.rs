//! Reads the text that Antigravity's `/usage` prints. Its part about the plan looks like this:
//!
//! ```text
//! ### Quota
//! - **Gemini Models**
//!   - Weekly Limit Remaining: 97% (resets 2030-01-07 00:42 GMT)
//! ```

use serde_json::Map;

use crate::quota::{QuotaMeter, QuotaPool};

/// The pools in the text. `None` when it holds no limit that can be read.
/// A line of another shape is left out, and so is a pool with no limit.
pub fn read_quota_text(text: &str) -> Option<Vec<QuotaPool>> {
    let mut pools: Vec<QuotaPool> = Vec::new();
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
            pools.push(new_pool(name));
        } else if let (Some(pool), Some(meter)) = (pools.last_mut(), read_meter(line)) {
            pool.meters.push(meter);
        }
    }
    pools.retain(|pool| !pool.meters.is_empty());
    (!pools.is_empty()).then_some(pools)
}

fn read_pool_name(line: &str) -> Option<&str> {
    line.strip_prefix("- **")?.strip_suffix("**")
}

fn new_pool(name: &str) -> QuotaPool {
    QuotaPool {
        pool_id: name.to_string(),
        label: Some(name.to_string()),
        state: None,
        meters: Vec::new(),
        extra: Map::new(),
    }
}

/// Reads a line such as `- Weekly Limit Remaining: 97% (resets 2030-01-07 00:42 GMT)`.
fn read_meter(line: &str) -> Option<QuotaMeter> {
    let (name, rest) = line.strip_prefix("- ")?.split_once(" Remaining: ")?;
    let (percent, rest) = rest.split_once('%')?;
    let remaining: f64 = percent.parse().ok()?;
    if !(0.0..=100.0).contains(&remaining) {
        return None;
    }
    let window = (name == "Weekly Limit").then(|| "P7D".to_string());
    Some(QuotaMeter {
        meter_id: name.to_string(),
        label: Some(name.to_string()),
        used_percent: Some(100.0 - remaining),
        window,
        resets_at: read_reset_time(rest.trim()),
        status: None,
        extra: Map::new(),
    })
}

/// Turns `(resets 2030-01-07 00:42 GMT)` into RFC 3339.
fn read_reset_time(text: &str) -> Option<String> {
    let time = text.strip_prefix("(resets ")?.strip_suffix(" GMT)")?;
    let (date, clock) = time.split_once(' ')?;
    let has_shape = has_shape(date, "0000-00-00") && has_shape(clock, "00:00");
    has_shape.then(|| format!("{date}T{clock}:00Z"))
}

/// Whether the text has a digit wherever `shape` has a zero, and is the same everywhere else.
fn has_shape(text: &str, shape: &str) -> bool {
    text.len() == shape.len()
        && text
            .chars()
            .zip(shape.chars())
            .all(|(character, expected)| {
                if expected == '0' {
                    character.is_ascii_digit()
                } else {
                    character == expected
                }
            })
}
