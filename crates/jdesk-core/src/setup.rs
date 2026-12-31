//! Where each agent keeps what its user has set up, and whether that stops a push.
//!
//! The parsers take only what they look for. Nothing of the text of these files goes further than a yes or a no, or the
//! command of a hook whose script has to be looked in.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

/// What an agent's set-up is read from, as paths from the home folder.
#[derive(Debug, Clone, Copy)]
pub struct SetupFiles {
    /// The files that can hold the user's own instructions. The first that is there counts.
    pub instructions: &'static [&'static str],
    /// The folders with the user's own skills. A skill is a folder there with a `SKILL.md`.
    pub skills: &'static [&'static str],
    pub guard: GuardFiles,
}

/// Where a guard against pushes can be.
#[derive(Debug, Clone, Copy)]
pub struct GuardFiles {
    /// A file, or a folder with files.
    pub path: &'static str,
    /// What the name of each file in a folder ends in.
    pub ending: &'static str,
    pub read: fn(&str) -> PushGuard,
}

/// Whether the text of a file has the agent ask before a push, or refuse it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushGuard {
    There,
    Missing,
    /// It is there when one of these commands runs a script that looks for a push.
    InScript(Vec<String>),
}

fn there(is_there: bool) -> PushGuard {
    if is_there {
        PushGuard::There
    } else {
        PushGuard::Missing
    }
}

// Claude

#[derive(Deserialize)]
struct ClaudeSettings {
    #[serde(default, rename = "disableAllHooks")]
    has_hooks_off: bool,
    #[serde(default)]
    hooks: BTreeMap<String, Vec<Matcher>>,
    #[serde(default)]
    permissions: Permissions,
}

#[derive(Default, Deserialize)]
struct Permissions {
    #[serde(default)]
    ask: Vec<String>,
    #[serde(default)]
    deny: Vec<String>,
}

#[derive(Deserialize)]
struct Matcher {
    matcher: Option<String>,
    #[serde(default)]
    hooks: Vec<Hook>,
}

#[derive(Deserialize)]
struct Hook {
    command: Option<String>,
}

/// The rules of Claude that cover every push.
const CLAUDE_RULES: [&str; 5] = [
    "Bash",
    "Bash(git:*)",
    "Bash(git push)",
    "Bash(git push:*)",
    "Bash(git push *)",
];

/// Reads `settings.json` of Claude: a rule that asks before a push or refuses it, or a hook before each shell command.
pub fn guard_in_claude_settings(text: &str) -> PushGuard {
    let Ok(settings) = serde_json::from_str::<ClaudeSettings>(text) else {
        return PushGuard::Missing;
    };
    let Permissions { ask, deny } = &settings.permissions;
    let mut rules = ask.iter().chain(deny);
    if rules.any(|rule| CLAUDE_RULES.contains(&rule.as_str())) {
        return PushGuard::There;
    }
    if settings.has_hooks_off {
        return PushGuard::Missing;
    }
    let commands: Vec<String> = settings
        .hooks
        .get("PreToolUse")
        .into_iter()
        .flatten()
        .filter(|matcher| is_for_shell(matcher.matcher.as_deref()))
        .flat_map(|matcher| &matcher.hooks)
        .filter_map(|hook| hook.command.clone())
        .collect();
    if commands.is_empty() {
        return PushGuard::Missing;
    }
    PushGuard::InScript(commands)
}

/// A matcher names tools with `|` between them. An empty one, and `*`, is for every tool.
fn is_for_shell(matcher: Option<&str>) -> bool {
    let matcher = matcher.unwrap_or_default();
    matcher.is_empty() || matcher == "*" || matcher.split('|').any(|tool| tool.trim() == "Bash")
}

/// Whether a script, or a hook's own command, looks for a push. A comment does not count.
pub fn looks_for_push(text: &str) -> bool {
    text.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#') && !line.starts_with("//"))
        .any(|line| line.contains("push"))
}

// Codex

/// The patterns that cover every push, as `code_of` gives them.
const CODEX_PATTERNS: [&str; 3] = [
    r#"pattern=["git"]"#,
    r#"pattern=["git","push"]"#,
    r#"pattern=["git","push",]"#,
];
const CODEX_DECISIONS: [&str; 2] = [r#"decision="prompt""#, r#"decision="forbidden""#];

/// Reads a file of Codex's rules, which are calls of `prefix_rule` with a pattern and a decision.
pub fn guard_in_codex_rules(text: &str) -> PushGuard {
    let code = code_of(text);
    let mut rules = code.split("prefix_rule(").skip(1);
    there(rules.any(|rule| {
        CODEX_PATTERNS.iter().any(|pattern| rule.contains(pattern))
            && CODEX_DECISIONS
                .iter()
                .any(|decision| rule.contains(decision))
    }))
}

/// The text without comments and spaces, and with one kind of quote.
fn code_of(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(str::chars)
        .filter(|character| !character.is_whitespace())
        .map(|character| if character == '\'' { '"' } else { character })
        .collect()
}

// Antigravity

#[derive(Deserialize)]
struct Policies {
    #[serde(default)]
    rule: Vec<Policy>,
}

#[derive(Deserialize)]
struct Policy {
    decision: Option<String>,
    #[serde(rename = "commandPrefix")]
    command_prefix: Option<Value>,
}

/// Reads a file of Antigravity's policies. Each `[[rule]]` has the start of a command and a decision.
pub fn guard_in_policies(text: &str) -> PushGuard {
    let Ok(policies) = toml::from_str::<Policies>(text) else {
        return PushGuard::Missing;
    };
    let mut rules = policies.rule.iter();
    there(rules.any(|rule| {
        let stops = matches!(rule.decision.as_deref(), Some("ask_user" | "deny"));
        stops && rule.command_prefix.as_ref().is_some_and(covers_push)
    }))
}

/// A rule names one start of a command, or a list of them.
fn covers_push(prefix: &Value) -> bool {
    let is_push =
        |prefix: &Value| matches!(prefix.as_str().map(str::trim), Some("git" | "git push"));
    match prefix {
        Value::Array(prefixes) => prefixes.iter().any(is_push),
        prefix => is_push(prefix),
    }
}

// Instructions

/// The path in a line that pulls in another file, such as `@notes/style.md`. Only a Markdown file counts, so that no other
/// kind of file is ever opened for one.
pub fn imported_file(line: &str) -> Option<&str> {
    let path = line.trim().strip_prefix('@')?;
    let is_one_path = !path.contains(char::is_whitespace);
    (is_one_path && path.ends_with(".md")).then_some(path)
}

/// Whether two texts say the same. Empty lines and spaces at the end of a line don't count.
pub fn is_same_text(one: &str, other: &str) -> bool {
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.trim_end().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    };
    lines(one) == lines(other)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_claude_rule_or_a_hook_on_shell_commands_can_guard_a_push() {
        let ruled = |list: &str, rule: &str| {
            guard_in_claude_settings(&json!({ "permissions": { list: [rule] } }).to_string())
        };
        assert_eq!(ruled("ask", "Bash(git push:*)"), PushGuard::There);
        assert_eq!(ruled("deny", "Bash(git:*)"), PushGuard::There);
        assert_eq!(ruled("allow", "Bash(git push:*)"), PushGuard::Missing);
        // It covers one kind of push alone.
        assert_eq!(
            ruled("deny", "Bash(git push --force:*)"),
            PushGuard::Missing
        );

        let hooked = |matcher: &str, is_off: bool| {
            let hooks = json!([{ "type": "command", "command": "sh look.sh" }]);
            let settings = json!({
                "disableAllHooks": is_off,
                "hooks": { "PreToolUse": [{ "matcher": matcher, "hooks": hooks }] },
            });
            guard_in_claude_settings(&settings.to_string())
        };
        let in_script = PushGuard::InScript(vec!["sh look.sh".to_string()]);
        for matcher in ["Bash", "Edit|Bash", "", "*"] {
            assert_eq!(hooked(matcher, false), in_script, "{matcher}");
        }
        assert_eq!(hooked("Edit", false), PushGuard::Missing);
        assert_eq!(hooked("Bash", true), PushGuard::Missing);
        assert_eq!(guard_in_claude_settings("{"), PushGuard::Missing);
    }

    #[test]
    fn a_word_in_a_comment_of_a_script_is_no_guard() {
        assert!(looks_for_push(
            "read command\ncase $command in *push*) exit 2 ;; esac"
        ));
        assert!(!looks_for_push(
            "#!/bin/sh\n# Says nothing of a push.\nexit 0"
        ));
    }

    #[test]
    fn a_codex_rule_guards_a_push_when_it_covers_every_push_and_stops_it() {
        let rule = |pattern: &str, decision: &str| {
            guard_in_codex_rules(&format!(
                "prefix_rule(\n  pattern = {pattern},\n  decision = {decision},\n)"
            ))
        };
        let push = r#"["git", "push"]"#;
        assert_eq!(rule(push, r#""prompt""#), PushGuard::There);
        assert_eq!(rule("['git', 'push']", "'forbidden'"), PushGuard::There);
        assert_eq!(rule(push, r#""allow""#), PushGuard::Missing);
        let forced = r#"["git", "push", "--force"]"#;
        assert_eq!(rule(forced, r#""prompt""#), PushGuard::Missing);
        // The two halves are of different rules, and the whole one is a comment.
        let halves = format!(
            "prefix_rule(pattern={push}, decision=\"allow\")\n\
             prefix_rule(pattern=[\"rm\"], decision=\"prompt\")\n\
             # prefix_rule(pattern={push}, decision=\"prompt\")"
        );
        assert_eq!(guard_in_codex_rules(&halves), PushGuard::Missing);
    }

    #[test]
    fn a_policy_guards_a_push_when_it_covers_every_push_and_stops_it() {
        let rule = |prefix: &str, decision: &str| {
            guard_in_policies(&format!(
                "[[rule]]\ntoolName = \"run_shell_command\"\ncommandPrefix = {prefix}\n\
                 decision = \"{decision}\"\npriority = 9"
            ))
        };
        assert_eq!(rule("\"git push\"", "ask_user"), PushGuard::There);
        let several = "[\"npm publish\", \"git push\"]";
        assert_eq!(rule(several, "deny"), PushGuard::There);
        assert_eq!(rule("\"git push\"", "allow"), PushGuard::Missing);
        assert_eq!(rule("\"git push --force\"", "deny"), PushGuard::Missing);
        assert_eq!(guard_in_policies("[[rule"), PushGuard::Missing);
    }

    #[test]
    fn only_a_markdown_file_on_a_line_of_its_own_is_pulled_in() {
        let path = "~/notes/style.md";
        assert_eq!(imported_file("  @~/notes/style.md "), Some(path));
        for line in [
            "@auth.json",
            "@.env",
            "See @a.md",
            "@a.md and more",
            "me@a.md",
        ] {
            assert_eq!(imported_file(line), None, "{line}");
        }
    }

    #[test]
    fn empty_lines_make_no_difference_between_two_texts() {
        assert!(is_same_text("# Boats\n\nRow.  \n", "# Boats\nRow."));
        assert!(!is_same_text("Row.", "Sail."));
    }
}
