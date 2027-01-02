//! The tools of jdesk's own MCP server, with which a chat starts subagents in other agents and gets their answers.
//!
//! A start returns at once and a wait can be repeated, because no agent lets one call run for as long as a subagent may
//! work, and Antigravity runs its calls one after the other.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::options::OptionChoice;
use crate::record::{Agent, ChatStatus, HoldReason, TurnStatus};

/// The name of the server in every agent.
pub const SERVER_NAME: &str = "jdesk";
pub const START_TOOL: &str = "start_subagent";
pub const WAIT_TOOL: &str = "wait_for_subagents";
/// How many subagents one turn may start in other agents.
pub const MOST_IN_A_TURN: usize = 4;

/// An agent that a chat can start a subagent in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedAgent {
    pub agent: Agent,
    /// Empty when the agent has never said what it offers. A subagent then runs on the agent's own model.
    pub models: Vec<OptionChoice>,
    pub efforts: Vec<String>,
    pub current_model: Option<String>,
    pub model_efforts: BTreeMap<String, Vec<String>>,
}

/// The arguments of `START_TOOL`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StartArguments {
    pub agent: Agent,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub title: String,
    pub prompt: String,
}

/// The arguments of `WAIT_TOOL`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WaitArguments {
    pub ids: Vec<String>,
}

/// How a subagent in another agent is getting on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildNews {
    pub id: String,
    pub agent: Agent,
    pub title: String,
    /// The status of its first turn.
    pub status: TurnStatus,
    pub state: ChatStatus,
    pub queue_held_reason: Option<HoldReason>,
    /// Why the turn failed, or why there was none.
    pub error: Option<String>,
    /// The agent's own reason for the end of the turn.
    pub stop_reason: Option<String>,
    /// What the agent said last in the turn.
    pub answer: Option<Answer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    /// Whether the text stops before the end of what the agent said.
    pub is_cut: bool,
}

impl ChildNews {
    pub fn is_over(&self) -> bool {
        self.status != TurnStatus::Running
    }

    fn state_text(&self) -> String {
        let agent = self.agent.title();
        let error = self.error.as_deref().unwrap_or("it gave no reason");
        match self.status {
            TurnStatus::Running => match (self.queue_held_reason, self.state) {
                (Some(HoldReason::NoPlace), _) => {
                    "It waits, because as many chats as may be awake are working. It starts by itself.".to_string()
                }
                (_, ChatStatus::Approval) => "It waits for the user to approve something.".to_string(),
                (_, ChatStatus::Question) => "It waits for the user to answer a question.".to_string(),
                _ => "It is still working.".to_string(),
            },
            TurnStatus::Ended if self.stop_reason.as_deref() == Some("cancelled") => {
                "It stopped early, because the user refused something that it asked for.".to_string()
            }
            TurnStatus::Ended if self.answer.is_none() => "It ended without an answer.".to_string(),
            TurnStatus::Ended => "It is done.".to_string(),
            TurnStatus::Failed => format!("It failed. {agent} said: {error}"),
            TurnStatus::Cancelled => "The user stopped it.".to_string(),
            TurnStatus::CutShort => "It was cut short, because its agent stopped.".to_string(),
        }
    }
}

/// What the model reads of its subagents after a wait.
pub fn describe(children: &[ChildNews]) -> String {
    let mut parts: Vec<String> = children.iter().map(describe_one).collect();
    if !children.iter().all(ChildNews::is_over) {
        parts.push(format!(
            "Call {WAIT_TOOL} again for the ones that are not done."
        ));
    }
    parts.join("\n\n")
}

fn describe_one(child: &ChildNews) -> String {
    let ChildNews { id, title, .. } = child;
    let agent = child.agent.title();
    let mut text = format!("## {title} ({agent}, {id})\n{}", child.state_text());
    if let Some(answer) = child.answer.as_ref().filter(|_| child.is_over()) {
        let place = if answer.is_cut {
            " (the start of it)"
        } else {
            ""
        };
        text.push_str(&format!("\n\nIts answer{place}:\n\n{}", answer.text));
    }
    text
}

/// The tools as `tools/list` gives them.
pub fn tools(offered: &[OfferedAgent]) -> Value {
    let agents: Vec<&str> = offered.iter().map(|one| one.agent.name()).collect();
    let start = format!(
        "Starts a subagent in another coding agent, in the same folder, and returns its ID at once. Use it only when the \
         user asks for another agent or for one of its models. For a subagent of your own kind, use your own tools. \
         Several can be started one after the other and then run at the same time, at most {MOST_IN_A_TURN} in a turn. \
         Each is a new chat that uses the plan of its own agent, and 15,000 to 40,000 tokens go to its set-up. It sees \
         nothing of this chat, so the prompt has to say all that it needs. Get the answers with {WAIT_TOOL}.\n\n{}",
        describe_offer(offered)
    );
    let wait = "Waits until all of these subagents are done and returns their answers. After two and a half minutes it \
                returns how each one is getting on. Call it again then, until all of them are done.";
    // Claude leaves the tools of a server out until it has searched for them, unless a tool says this.
    let always_there = json!({ "anthropic/alwaysLoad": true });
    json!([
        {
            "name": START_TOOL,
            "title": "Start a subagent",
            "description": start,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "agent": { "type": "string", "enum": agents },
                    "model": { "type": "string", "description": "The ID of a model of that agent. Leave it out for the agent's own choice." },
                    "effort": { "type": "string", "description": "Omit for recommended/default." },
                    "title": { "type": "string", "description": "What it does, in three to six words. The user reads it." },
                    "prompt": { "type": "string", "description": "The whole task." },
                },
                "required": ["agent", "title", "prompt"],
            },
            "_meta": always_there,
        },
        {
            "name": WAIT_TOOL,
            "title": "Wait for subagents",
            "description": wait,
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ids": { "type": "array", "items": { "type": "string" }, "minItems": 1, "description": "The IDs that the starts returned." },
                },
                "required": ["ids"],
            },
            "annotations": { "readOnlyHint": true },
            "_meta": always_there,
        },
    ])
}

/// The agents with their models, a line for each.
fn describe_offer(offered: &[OfferedAgent]) -> String {
    let lines = offered.iter().map(|offer| {
        let mut grouped: BTreeMap<&[String], Vec<&str>> = BTreeMap::new();
        for model in &offer.models {
            let levels = offer
                .model_efforts
                .get(&model.value)
                .map(Vec::as_slice)
                .unwrap_or_else(|| {
                    if offer.current_model.as_ref() == Some(&model.value) {
                        &offer.efforts
                    } else {
                        &[]
                    }
                });
            grouped.entry(levels).or_default().push(&model.value);
        }
        let models = if grouped.is_empty() {
            "only its own choice of model".to_string()
        } else {
            grouped
                .into_iter()
                .map(|(levels, models)| {
                    let models = models.join(", ");
                    if levels.is_empty() {
                        models
                    } else {
                        format!("{models} [{}]", levels.join("/"))
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!(
            "- {} ({}): {models}",
            offer.agent.name(),
            offer.agent.title()
        )
    });
    let lines: Vec<String> = lines.collect();
    format!("Models [efforts]:\n{}", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn child(status: TurnStatus) -> ChildNews {
        ChildNews {
            id: "child".to_string(),
            agent: Agent::Codex,
            title: "Count the jars".to_string(),
            status,
            state: ChatStatus::Idle,
            queue_held_reason: None,
            error: None,
            stop_reason: None,
            answer: None,
        }
    }

    #[test]
    fn an_answer_is_given_only_once_the_subagent_is_done() {
        let answer = Some(Answer {
            text: "Forty jars.".to_string(),
            is_cut: false,
        });
        let working = ChildNews {
            answer: answer.clone(),
            state: ChatStatus::Working,
            ..child(TurnStatus::Running)
        };
        let done = ChildNews {
            answer,
            ..child(TurnStatus::Ended)
        };
        let text = describe(&[done.clone(), working]);
        assert_eq!(text.matches("Forty jars.").count(), 1);
        assert!(text.contains(WAIT_TOOL));
        assert!(!describe(&[done]).contains(WAIT_TOOL));
    }

    #[test]
    fn each_bad_end_has_a_sentence_of_its_own() {
        let refused = ChildNews {
            stop_reason: Some("cancelled".to_string()),
            ..child(TurnStatus::Ended)
        };
        let over_limit = ChildNews {
            error: Some("You have hit your limit.".to_string()),
            ..child(TurnStatus::Failed)
        };
        let ends = [
            refused,
            over_limit,
            child(TurnStatus::Ended),
            child(TurnStatus::Cancelled),
            child(TurnStatus::CutShort),
        ];
        let texts: std::collections::BTreeSet<String> =
            ends.iter().map(ChildNews::state_text).collect();
        assert_eq!(texts.len(), ends.len());
        assert!(
            texts
                .iter()
                .any(|text| text.contains("You have hit your limit."))
        );
    }
}
