//! What a session lets the user choose: its models, effort levels and modes.
//!
//! Every agent sends these as ACP config options. An agent picks the ID of each option itself, such as
//! `reasoning_effort`, so an option is known by its category.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum OptionKind {
    Model,
    Effort,
    Mode,
}

impl OptionKind {
    fn category(self) -> &'static str {
        match self {
            OptionKind::Model => "model",
            OptionKind::Effort => "thought_level",
            OptionKind::Mode => "mode",
        }
    }

    /// The name of the chat's column, and of the option in the API.
    pub fn name(self) -> &'static str {
        match self {
            OptionKind::Model => "model",
            OptionKind::Effort => "effort",
            OptionKind::Mode => "mode",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionOptions {
    pub models: Vec<OptionChoice>,
    pub efforts: Vec<OptionChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    /// Effort levels advertised for each model, when the agent supplies profiles.
    pub model_efforts: Option<BTreeMap<String, Vec<String>>>,
    /// The permission modes.
    pub modes: Vec<OptionChoice>,
}

impl SessionOptions {
    pub fn choices(&self, kind: OptionKind) -> &[OptionChoice] {
        match kind {
            OptionKind::Model => &self.models,
            OptionKind::Effort => &self.efforts,
            OptionKind::Mode => &self.modes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OptionChoice {
    pub value: String,
    pub name: String,
}

/// What is chosen in a session now. `None` for an option that it does not have.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ChosenOptions {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: Option<String>,
}

/// What a session offers, and what it opens with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offer {
    pub options: SessionOptions,
    pub commands: Vec<SlashCommand>,
    pub chosen: ChosenOptions,
}

/// Reads an agent's `configOptions`.
pub fn session_options(config: &Value) -> SessionOptions {
    let choices = |kind| {
        find_option(config, kind)
            .map(choices_of)
            .unwrap_or_default()
    };
    SessionOptions {
        models: choices(OptionKind::Model),
        efforts: choices(OptionKind::Effort),
        model_efforts: model_efforts(config),
        modes: choices(OptionKind::Mode),
    }
}

/// What is chosen, by an agent's `configOptions`.
pub fn chosen_options(config: &Value) -> ChosenOptions {
    let chosen = |kind| {
        Some(
            find_option(config, kind)?["currentValue"]
                .as_str()?
                .to_string(),
        )
    };
    ChosenOptions {
        model: chosen(OptionKind::Model),
        effort: chosen(OptionKind::Effort),
        mode: chosen(OptionKind::Mode),
    }
}

/// The agent's own ID for an option. `None` when the session does not have it.
pub fn option_id(config: &Value, kind: OptionKind) -> Option<String> {
    Some(find_option(config, kind)?["id"].as_str()?.to_string())
}

fn find_option(config: &Value, kind: OptionKind) -> Option<&Value> {
    let options = config.as_array()?;
    options
        .iter()
        .find(|option| option["category"] == kind.category())
}

/// The choices of one option. An agent may put them in groups.
fn choices_of(option: &Value) -> Vec<OptionChoice> {
    entries(option)
        .into_iter()
        .filter_map(|entry| {
            let value = entry["value"].as_str()?;
            Some(OptionChoice {
                value: value.to_string(),
                name: entry["name"].as_str().unwrap_or(value).to_string(),
            })
        })
        .collect()
}

fn entries(option: &Value) -> Vec<&Value> {
    let mut found = Vec::new();
    for entry in option["options"].as_array().into_iter().flatten() {
        if entry["options"].is_array() {
            found.extend(entries(entry));
        } else {
            found.push(entry);
        }
    }
    found
}

fn model_efforts(config: &Value) -> Option<BTreeMap<String, Vec<String>>> {
    let option = find_option(config, OptionKind::Model)?;
    let profiles: BTreeMap<_, _> = entries(option)
        .into_iter()
        .filter_map(|entry| {
            let model = entry["value"].as_str()?;
            let source = entry
                .pointer("/_meta/jetbrains/air/reasoningEfforts/values")?
                .as_array()?;
            let values = source
                .iter()
                .map(|one| one.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()?;
            Some((model.to_string(), values))
        })
        .collect();
    (!profiles.is_empty()).then_some(profiles)
}

/// An advertised recommendation for the current model that the session can select.
pub fn recommended_effort(config: &Value) -> Option<&str> {
    let option = find_option(config, OptionKind::Effort)?;
    let recommended = option
        .pointer("/_meta/jetbrains/air/recommendedValue")
        .and_then(Value::as_str)
        .or_else(|| {
            let model = find_option(config, OptionKind::Model)?;
            let chosen = model["currentValue"].as_str()?;
            entries(model)
                .into_iter()
                .find(|entry| entry["value"] == chosen)?
                .pointer("/_meta/jetbrains/air/reasoningEfforts/recommended")?
                .as_str()
        })?;
    entries(option)
        .iter()
        .any(|entry| entry["value"] == recommended)
        .then_some(recommended)
}

/// A command that is typed with a `/` in front.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub source: CommandSource,
    /// Null for a command that takes no text after its name.
    pub input: Option<CommandInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandInput {
    pub hint: String,
}

/// Where a command comes from, as far as the agent tells.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CommandSource {
    /// A skill in the user's own folder.
    User,
    /// A skill of the project that the chat is in.
    Project,
    /// A skill that a plugin brings.
    Plugin,
    /// A skill that comes with the user's account.
    Account,
    /// A skill with no word on where it is from.
    Skill,
    /// Built into the agent, or not told apart from what is.
    #[default]
    Agent,
}

/// The source of a command, and its description without the mark that told it.
/// Claude ends a skill's description with its source. Codex starts a skill's name with `$`. Both name a plugin's skills `plugin:skill`.
fn command_source<'a>(name: &str, description: &'a str) -> (CommandSource, &'a str) {
    let marks = [
        (" (user)", CommandSource::User),
        (" (project)", CommandSource::Project),
        (" (claude.ai sync)", CommandSource::Account),
    ];
    for (mark, source) in marks {
        if let Some(description) = description.strip_suffix(mark) {
            return (source, description);
        }
    }
    let source = if name.contains(':') {
        CommandSource::Plugin
    } else if name.starts_with('$') {
        CommandSource::Skill
    } else {
        CommandSource::Agent
    };
    (source, description)
}

/// Reads commands that were stored. One from before commands had a source gets it from the marks that are still on it.
pub fn stored_commands(commands: &Value) -> Vec<SlashCommand> {
    let read = |command: &Value| match command.get("source") {
        Some(_) => serde_json::from_value(command.clone()).ok(),
        None => slash_commands(&Value::Array(vec![command.clone()])).pop(),
    };
    let commands = commands.as_array().into_iter().flatten();
    commands.filter_map(read).collect()
}

/// Marks the commands that are skills of the user's own. `skills` holds the names of those skills.
/// An agent that starts the name of a skill with `$` means something else by a name without it.
pub fn mark_own_skills(commands: &mut [SlashCommand], skills: &BTreeSet<String>) {
    let has_marked_skills = commands.iter().any(|command| command.name.starts_with('$'));
    for command in commands {
        let name = match command.name.strip_prefix('$') {
            Some(name) => name,
            None if has_marked_skills => continue,
            None => command.name.as_str(),
        };
        if skills.contains(name) {
            command.source = CommandSource::User;
        }
    }
}

/// Reads an agent's `availableCommands`. A command with no name is left out.
pub fn slash_commands(commands: &Value) -> Vec<SlashCommand> {
    let read = |command: &Value| {
        let hint = command["input"]["hint"].as_str();
        let name = command["name"].as_str()?;
        let description = command["description"].as_str().unwrap_or_default();
        let (source, description) = command_source(name, description);
        Some(SlashCommand {
            name: name.to_string(),
            description: description.to_string(),
            source,
            input: hint.map(|hint| CommandInput {
                hint: hint.to_string(),
            }),
        })
    };
    commands
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(read)
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_option_is_known_by_its_category_whatever_the_agent_calls_it() {
        for id in ["effort", "reasoning_effort", "thought_level"] {
            let config = json!([
                { "id": "agent", "currentValue": "default", "options": [{ "value": "default" }] },
                { "id": id, "category": "thought_level", "currentValue": "high",
                  "options": [{ "value": "low", "name": "Low" }, { "value": "high" }] },
            ]);
            let options = session_options(&config);
            let choice = |value: &str, name: &str| OptionChoice {
                value: value.to_string(),
                name: name.to_string(),
            };
            assert_eq!(
                options.efforts,
                [choice("low", "Low"), choice("high", "high")]
            );
            assert_eq!((options.models, options.modes), (vec![], vec![]));
            assert_eq!(option_id(&config, OptionKind::Effort).as_deref(), Some(id));
            let chosen = chosen_options(&config);
            assert_eq!(chosen.effort.as_deref(), Some("high"));
            assert_eq!((chosen.model, chosen.mode), (None, None));
        }
    }

    #[test]
    fn choices_in_groups_make_one_list() {
        let config = json!([{ "id": "model", "category": "model", "options": [
            { "group": "new", "name": "New", "options": [{ "value": "a" }, { "value": "b" }] },
            { "value": "c" },
            { "value": 4 },
        ]}]);
        let models = session_options(&config).models;
        let values: Vec<&str> = models.iter().map(|model| model.value.as_str()).collect();
        assert_eq!(values, ["a", "b", "c"]);
        assert_eq!(session_options(&json!(null)), SessionOptions::default());
    }

    #[test]
    fn a_command_needs_only_a_name() {
        let commands = slash_commands(&json!([
            { "name": "plan" },
            { "name": "review", "description": "Review", "input": { "hint": "[number]" } },
            { "name": "init", "description": "Start", "input": null },
            { "description": "No name" },
        ]));
        let names: Vec<&str> = commands
            .iter()
            .map(|command| command.name.as_str())
            .collect();
        assert_eq!(names, ["plan", "review", "init"]);
        assert_eq!(commands[1].input.as_ref().unwrap().hint, "[number]");
        assert_eq!((&commands[0].input, &commands[2].input), (&None, &None));
    }

    #[test]
    fn a_skill_of_the_users_own_is_known_by_its_name() {
        let skills = BTreeSet::from(["fold".to_string(), "review".to_string()]);
        let sources = |names: &[&str]| {
            let listed: Vec<Value> = names.iter().map(|name| json!({ "name": name })).collect();
            let mut commands = slash_commands(&json!(listed));
            mark_own_skills(&mut commands, &skills);
            let sources: Vec<CommandSource> =
                commands.iter().map(|command| command.source).collect();
            sources
        };
        let (own, skill, agent) = (
            CommandSource::User,
            CommandSource::Skill,
            CommandSource::Agent,
        );
        // This agent has a command of its own with the name of a skill.
        assert_eq!(sources(&["$fold", "$tides", "review"]), [own, skill, agent]);
        assert_eq!(sources(&["$review", "review"]), [own, agent]);
        assert_eq!(sources(&["fold", "tides", "review"]), [own, agent, own]);
    }

    #[test]
    fn a_command_tells_where_it_is_from() {
        let read = |name: &str, description: &str| {
            let command = json!([{ "name": name, "description": description }]);
            let command = slash_commands(&command).remove(0);
            (command.source, command.description)
        };
        let expected = [
            (
                "tides",
                "Log tides (user)",
                CommandSource::User,
                "Log tides",
            ),
            (
                "deploy",
                "Ship it (project)",
                CommandSource::Project,
                "Ship it",
            ),
            (
                "maps",
                "Draw (claude.ai sync)",
                CommandSource::Account,
                "Draw",
            ),
            ("boats:fold", "Fold", CommandSource::Plugin, "Fold"),
            ("$boats:fold", "Fold", CommandSource::Plugin, "Fold"),
            ("$fold", "Fold", CommandSource::Skill, "Fold"),
            (
                "compact",
                "Shorten (user) chats",
                CommandSource::Agent,
                "Shorten (user) chats",
            ),
        ];
        for (name, given, source, description) in expected {
            assert_eq!(
                read(name, given),
                (source, description.to_string()),
                "{name}"
            );
        }
    }

    #[test]
    fn a_stored_command_with_no_source_gets_it_from_its_marks() {
        let stored = json!([
            { "name": "tides", "description": "Log tides (user)", "input": null },
            { "name": "$fold", "description": "Fold", "input": null },
            { "name": "review", "description": "Review (user)", "source": "plugin", "input": null },
        ]);
        let commands = stored_commands(&stored);
        let sources: Vec<CommandSource> = commands.iter().map(|command| command.source).collect();
        let expected = [
            CommandSource::User,
            CommandSource::Skill,
            CommandSource::Plugin,
        ];
        assert_eq!(sources, expected);
        assert_eq!(commands[0].description, "Log tides");
        assert_eq!(commands[2].description, "Review (user)");
    }
}
