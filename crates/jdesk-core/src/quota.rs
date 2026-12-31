//! How much of a plan is used, by the standard `quota/status_update`.

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::line::RawLine;

/// One allowance of a plan, such as the plan itself or the weekly allowance of one model.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaPool {
    pub pool_id: String,
    pub label: Option<String>,
    /// As the agent gave it, such as `available` or `unavailable`.
    pub state: Option<String>,
    /// Empty for a pool that is not measured.
    #[serde(default)]
    pub meters: Vec<QuotaMeter>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// How far one limit of a pool is used, such as its 5-hour limit.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaMeter {
    pub meter_id: String,
    pub label: Option<String>,
    pub used_percent: Option<f64>,
    /// The length of the window as an ISO 8601 duration, such as `PT5H`.
    pub window: Option<String>,
    /// When the window starts again, in RFC 3339.
    pub resets_at: Option<String>,
    /// As the agent gave it, such as `ok` or `exceeded`.
    pub status: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Every pool of the plan, which replace the ones before. `None` when the line is about something else.
/// A pool that does not have the standard's shape is left out.
pub fn read_quota(line: &RawLine) -> Option<Vec<QuotaPool>> {
    if line.message["method"] != "quota/status_update" {
        return None;
    }
    let mut pools = Vec::new();
    for pool in line.message["params"]["pools"].as_array()? {
        if let Ok(pool) = serde_json::from_value(pool.clone()) {
            pools.push(pool);
        }
    }
    Some(pools)
}
