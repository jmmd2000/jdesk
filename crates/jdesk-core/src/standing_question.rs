//! A question that stands until the user answers it, also when the turn that asked it is over.
//!
//! An agent asks it with a tool of its own, and there is no request to reply to. The answer goes to the agent as a
//! prompt, in plain words.

use serde::Serialize;
use serde_json::{Map, Value};

/// What the ID of such a prompt has after the ID of the question's row. A client's own prompt has a UUID.
const ANSWER_MARK: &str = "-answer";
/// What the name of a form's field ends with when it takes an answer that is not among the choices.
const OWN_ANSWER_MARK: &str = "_custom";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StandingQuestion {
    pub session_id: String,
    /// The agent's own ID for the call that asked.
    pub agent_tool_id: String,
    pub message: String,
    /// The form's JSON schema, with a field for each question. The question is the field's title when there are several.
    pub form: Value,
}

/// The ID of the prompt that carries the answer to a question.
pub fn answer_prompt_id(question_id: &str) -> String {
    format!("{question_id}{ANSWER_MARK}")
}

/// Whether a prompt carries the answer to a question, and is not one that the user typed.
pub fn is_answer_prompt(prompt_id: &str) -> bool {
    prompt_id.ends_with(ANSWER_MARK)
}

/// The field that takes an own answer beside the choices of another one.
pub fn own_answer_field(field: &str) -> String {
    format!("{field}{OWN_ANSWER_MARK}")
}

/// The answer in plain words, with one line for each question. `None` when nothing was filled in.
pub fn answer_text(message: &str, form: &Value, values: &Map<String, Value>) -> Option<String> {
    let fields: Vec<(&String, &Value)> = form["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| !name.ends_with(OWN_ANSWER_MARK))
        .collect();
    let has_one = fields.len() == 1;
    let mut lines = Vec::new();
    for (name, field) in fields {
        let question = match field["title"].as_str() {
            Some(title) if !has_one => title,
            _ => message,
        };
        let own_answer = own_answer_field(name);
        let filled: Vec<&str> = [values.get(name), values.get(&own_answer)]
            .into_iter()
            .flatten()
            .flat_map(texts_in)
            .collect();
        if !filled.is_empty() {
            lines.push(format!("{question} {}", filled.join(", ")));
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// A value of the form as text: the one that was chosen or typed, or each one that was ticked.
fn texts_in(value: &Value) -> Vec<&str> {
    let values = match value {
        Value::Array(values) => values.as_slice(),
        one => std::slice::from_ref(one),
    };
    let texts = values.iter().filter_map(Value::as_str).map(str::trim);
    texts.filter(|text| !text.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn text(message: &str, form: &Value, values: Value) -> Option<String> {
        let Value::Object(values) = values else {
            panic!("not an object: {values}");
        };
        answer_text(message, form, &values)
    }

    #[test]
    fn an_answer_names_its_question_and_what_was_chosen_or_typed() {
        let form = json!({ "properties": {
            "question_0": { "type": "string", "title": "Answer" },
            "question_0_custom": { "type": "string", "title": "Other" },
        }});
        let ask = |values: Value| text("Which bed first?", &form, values);
        assert_eq!(
            ask(json!({ "question_0": "North" })).unwrap(),
            "Which bed first? North"
        );
        assert_eq!(
            ask(json!({ "question_0_custom": " The pots " })).unwrap(),
            "Which bed first? The pots"
        );
        assert_eq!(
            ask(json!({ "question_0": "North", "question_0_custom": "then the pots" })).unwrap(),
            "Which bed first? North, then the pots"
        );
        assert_eq!(ask(json!({})), None);
        assert_eq!(ask(json!({ "question_0": " ", "other": "North" })), None);
    }

    #[test]
    fn several_questions_have_a_line_each_and_one_with_no_answer_has_none() {
        let form = json!({ "properties": {
            "question_0": { "type": "string", "title": "Which bed?" },
            "question_1": { "type": "array", "title": "Which tools?" },
            "question_2": { "type": "string", "title": "When?" },
        }});
        let values = json!({ "question_1": ["Rake", "Hoe"], "question_0": "South" });
        assert_eq!(
            text("3 questions", &form, values).unwrap(),
            "Which bed? South\nWhich tools? Rake, Hoe"
        );
    }
}
