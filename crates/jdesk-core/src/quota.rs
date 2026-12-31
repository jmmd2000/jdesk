//! How much of a plan is used, as an agent reports it in `quota/status_update`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use crate::record::Agent;

/// One meter of a plan. A pool with no meter, such as one of credits, has one with an empty `meter`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct QuotaMeter {
    pub agent: Agent,
    #[serde(flatten)]
    pub news: MeterNews,
    /// When the agent reported it.
    pub seen_at: i64,
}

/// What an agent says of one meter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MeterNews {
    pub pool: String,
    pub meter: String,
    pub label: String,
    /// How long the meter runs, as an ISO 8601 duration such as `PT5H`.
    pub window: Option<String>,
    pub used_percent: Option<f64>,
    pub resets_at: Option<i64>,
    /// The state of the pool, as sent, such as `available`, `exhausted` or `unavailable`.
    pub state: Option<String>,
}

/// Reads the `params` of a `quota/status_update`. A pool or a meter with no ID is left out.
pub fn read_meters(params: &Value) -> Vec<MeterNews> {
    let mut meters = Vec::new();
    for pool in params["pools"].as_array().into_iter().flatten() {
        let Some(pool_id) = pool["poolId"].as_str() else {
            continue;
        };
        let of_pool = MeterNews {
            pool: pool_id.to_string(),
            meter: String::new(),
            label: text(&pool["label"]).unwrap_or_else(|| pool_id.to_string()),
            window: None,
            used_percent: None,
            resets_at: None,
            state: text(&pool["state"]),
        };
        let listed = pool["meters"]
            .as_array()
            .filter(|meters| !meters.is_empty());
        let Some(listed) = listed else {
            meters.push(of_pool);
            continue;
        };
        for meter in listed {
            let Some(meter_id) = meter["meterId"].as_str() else {
                continue;
            };
            meters.push(MeterNews {
                meter: meter_id.to_string(),
                label: text(&meter["label"]).unwrap_or_else(|| of_pool.label.clone()),
                window: text(&meter["window"]),
                used_percent: meter["usedPercent"].as_f64(),
                resets_at: meter["resetsAt"].as_str().and_then(milliseconds),
                ..of_pool.clone()
            });
        }
    }
    meters
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

/// Reads a time in RFC 3339.
pub(crate) fn milliseconds(time: &str) -> Option<i64> {
    let time = OffsetDateTime::parse(time, &Rfc3339).ok()?;
    i64::try_from(time.unix_timestamp_nanos() / 1_000_000).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_each_meter_and_each_pool_without_one() {
        let meters = read_meters(&json!({ "pools": [
            { "poolId": "plan", "label": "Plan usage", "state": "available", "meters": [
                { "meterId": "five_hour", "label": "5-hour limit", "usedPercent": 25, "window": "PT5H",
                  "resetsAt": "2026-12-31T04:40:00.250+01:00", "status": "ok" },
                { "meterId": "seven_day", "resetsAt": "soon" },
                { "label": "No ID" },
            ]},
            { "poolId": "credits", "state": "exhausted", "meters": [] },
            { "label": "No ID" },
        ]}));
        let plan = MeterNews {
            pool: "plan".to_string(),
            meter: "five_hour".to_string(),
            label: "5-hour limit".to_string(),
            window: Some("PT5H".to_string()),
            used_percent: Some(25.0),
            resets_at: Some(1_798_688_400_250),
            state: Some("available".to_string()),
        };
        let week = MeterNews {
            meter: "seven_day".to_string(),
            label: "Plan usage".to_string(),
            window: None,
            used_percent: None,
            resets_at: None,
            ..plan.clone()
        };
        let credits = MeterNews {
            pool: "credits".to_string(),
            meter: String::new(),
            label: "credits".to_string(),
            state: Some("exhausted".to_string()),
            ..week.clone()
        };
        assert_eq!(meters, [plan, week, credits]);
        assert_eq!(read_meters(&json!({ "pools": 4 })), []);
    }
}
