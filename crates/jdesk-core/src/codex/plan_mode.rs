//! Makes Codex's plan mode one of its permission modes.
//!
//! The adapter has planning as an option of its own, `collaboration_mode`, beside the mode that says what Codex may do
//! without asking. A chat that plans is in the mode `plan`, which is that option and the mode that asks first together.

use serde_json::Value;

use crate::agent::{ModeSetting, Translated};
use crate::change::Change;
use crate::line::RawLine;
use crate::options::OptionChoice;

/// The name of the mode, and the value of the adapter's option.
const PLAN: &str = "plan";
const OPTION: &str = "collaboration_mode";

/// Whether the session plans, by what the adapter said last.
#[derive(Debug, Default)]
pub struct PlanMode {
    is_on: bool,
}

impl PlanMode {
    /// Names the mode `plan` while the session plans.
    pub fn place(&mut self, line: &RawLine, mut translated: Translated) -> Translated {
        if let Some(is_on) = read_option(&line.message) {
            self.is_on = is_on;
        }
        if let Translated::Update(changes) = &mut translated {
            for change in changes {
                if let Change::Chosen(chosen) = change
                    && self.is_on
                    && chosen.mode.is_some()
                {
                    chosen.mode = Some(PLAN.to_string());
                }
            }
        }
        translated
    }
}

/// `None` when the line has no options.
fn read_option(message: &Value) -> Option<bool> {
    let in_reply = &message["result"]["configOptions"];
    let in_update = &message["params"]["update"]["configOptions"];
    let options = in_reply.as_array().or_else(|| in_update.as_array())?;
    let option = options.iter().find(|option| option["id"] == OPTION)?;
    Some(option["currentValue"] == PLAN)
}

pub fn setting<'a>(mode: &'a str, ask_first_mode: &'a str) -> ModeSetting<'a> {
    let is_plan = mode == PLAN;
    ModeSetting {
        mode: if is_plan { ask_first_mode } else { mode },
        option: Some((OPTION, if is_plan { PLAN } else { "default" })),
    }
}

pub fn add_to(modes: &mut Vec<OptionChoice>) {
    if !modes.is_empty() && modes.iter().all(|mode| mode.value != PLAN) {
        modes.push(OptionChoice {
            value: PLAN.to_string(),
            name: "Plan".to_string(),
        });
    }
}
