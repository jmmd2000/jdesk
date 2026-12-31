//! Antigravity asks the user something with a tool of its own, which nobody can reply to. It says the question again as
//! text and ends its turn. The call becomes a question that stands until it is answered.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::agent::Translated;
use crate::change::{Change, ToolCallChange};
use crate::line::{RawLine, SentRequests};
use crate::standing_question::{StandingQuestion, own_answer_field};
use crate::subagents::is_new_process;

/// The tool that asks.
const ASK_TOOL: &str = "ask_question";
/// Stands in front of the choice that the agent would take. It is shown, and is no part of the answer.
const RECOMMENDED: &str = "(Recommended) ";

/// The questions of one agent process.
#[derive(Debug, Default)]
pub struct Questions {
    /// Whether the turn is over in which each call asked, by the call's ID. The later lines of a call say nothing new, but
    /// a call that starts in another turn is another one.
    calls: BTreeMap<String, bool>,
}

#[derive(Deserialize)]
struct Asked {
    questions: Vec<AskedQuestion>,
}

#[derive(Deserialize)]
struct AskedQuestion {
    question: String,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default)]
    is_multi_select: bool,
}

impl Questions {
    pub fn place(
        &mut self,
        translated: Translated,
        line: &RawLine,
        sent: &SentRequests,
    ) -> Translated {
        if is_new_process(line, sent) {
            *self = Questions::default();
        }
        let changes = match translated {
            Translated::Update(changes) => changes,
            Translated::PromptEnded { .. } => {
                self.calls.values_mut().for_each(|is_over| *is_over = true);
                return translated;
            }
            _ => return translated,
        };
        let placed = changes
            .into_iter()
            .filter_map(|change| match change {
                Change::ToolCall(call) => self.place_call(call),
                other => Some(other),
            })
            .collect();
        Translated::Update(placed)
    }

    /// Gives the question that the call asks. A call whose arguments can't be read stays a tool call.
    fn place_call(&mut self, call: ToolCallChange) -> Option<Change> {
        let known = self.calls.get(&call.agent_tool_id);
        if known.is_some_and(|is_over| !(*is_over && call.starts_call)) {
            return None;
        }
        let Some(asked) = read_call(&call) else {
            return Some(Change::ToolCall(call));
        };
        self.calls.insert(call.agent_tool_id.clone(), false);
        Some(Change::QuestionStands(StandingQuestion {
            session_id: call.session_id,
            agent_tool_id: call.agent_tool_id,
            message: message_of(&asked),
            form: form_of(&asked),
        }))
    }
}

/// The questions in a call. `None` for a call of another tool, or with none that can be asked.
fn read_call(call: &ToolCallChange) -> Option<Vec<AskedQuestion>> {
    if call.extra.get("name")? != ASK_TOOL {
        return None;
    }
    let asked: Asked = serde_json::from_value(call.extra.get("args")?.clone()).ok()?;
    let can_be_asked = !asked.questions.is_empty()
        && asked
            .questions
            .iter()
            .all(|asked| !asked.question.trim().is_empty());
    can_be_asked.then_some(asked.questions)
}

fn message_of(asked: &[AskedQuestion]) -> String {
    match asked {
        [one] => one.question.clone(),
        several => format!("{} questions", several.len()),
    }
}

/// The form in the shape that Claude gives one: a field for each question, and one for an own answer beside its choices.
fn form_of(asked: &[AskedQuestion]) -> Value {
    let mut fields = Map::new();
    for (index, one) in asked.iter().enumerate() {
        let name = format!("question_{index}");
        let title = match asked.len() {
            1 => "Answer",
            _ => one.question.as_str(),
        };
        let choices = choices_of(&one.options);
        let has_choices = !choices.is_empty();
        let field = match (has_choices, one.is_multi_select) {
            (false, _) => json!({ "type": "string", "title": title }),
            (true, false) => json!({ "type": "string", "title": title, "oneOf": choices }),
            (true, true) => {
                json!({ "type": "array", "title": title, "items": { "anyOf": choices } })
            }
        };
        let own_answer = own_answer_field(&name);
        fields.insert(name, field);
        if has_choices {
            fields.insert(own_answer, json!({ "type": "string", "title": "Other" }));
        }
    }
    json!({ "type": "object", "properties": fields })
}

/// Each choice once, because two with one value can't be told apart in an answer.
fn choices_of(options: &[String]) -> Vec<Value> {
    let mut values = BTreeSet::new();
    let mut choices = Vec::new();
    for shown in options {
        let value = shown.strip_prefix(RECOMMENDED).unwrap_or(shown);
        if !value.trim().is_empty() && values.insert(value) {
            choices.push(json!({ "const": value, "title": shown }));
        }
    }
    choices
}
