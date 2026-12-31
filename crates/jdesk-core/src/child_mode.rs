//! The mode that a subagent in another agent starts in.

use crate::agent::Agent;
use crate::settings::SharedMode;

/// A mode of an agent that other agents have too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentMode {
    pub shared: SharedMode,
    /// The agent's own ID of it.
    pub id: &'static str,
    /// Whether the agent asks before it writes outside the working folder.
    pub stays_in_folder: bool,
}

/// The parent's mode under the child's own ID, or the mode in which the child asks first. It is the latter when the
/// child has no such mode, or has one that asks less than the parent's.
pub fn child_mode(parent: &dyn Agent, mode: Option<&str>, child: &dyn Agent) -> String {
    let of_parent = parent
        .shared_modes()
        .iter()
        .find(|one| Some(one.id) == mode);
    let same = of_parent.and_then(|of_parent| {
        child.shared_modes().iter().find(|one| {
            one.shared == of_parent.shared && (one.stays_in_folder || !of_parent.stays_in_folder)
        })
    });
    same.map_or(child.ask_first_mode(), |mode| mode.id)
        .to_string()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::agent::AgentCommand;
    use crate::antigravity::AntigravityAgent;
    use crate::claude::ClaudeAgent;
    use crate::codex::CodexAgent;

    /// The parent with its mode, and the child with the mode that it gets.
    type Case<'a> = (&'a dyn Agent, Option<&'a str>, &'a dyn Agent, &'a str);

    fn command() -> AgentCommand {
        AgentCommand {
            program: "/bin/made-up".to_string(),
            arguments: Vec::new(),
            environment: BTreeMap::new(),
        }
    }

    #[test]
    fn a_child_never_asks_less_than_its_parent() {
        let claude = ClaudeAgent::new(command());
        let codex = CodexAgent::new(command());
        let antigravity = AntigravityAgent::new(command());
        let cases: [Case; 9] = [
            (&claude, Some("acceptEdits"), &codex, "workspace-write"),
            (
                &claude,
                Some("bypassPermissions"),
                &codex,
                "agent-full-access",
            ),
            (&codex, Some("plan"), &antigravity, "plan"),
            (&antigravity, Some("auto"), &claude, "auto"),
            // Antigravity's own also write outside the folder.
            (&claude, Some("acceptEdits"), &antigravity, "default"),
            (&codex, Some("agent"), &antigravity, "default"),
            // It has none that never asks.
            (&codex, Some("agent-full-access"), &antigravity, "default"),
            (&claude, Some("a new mode"), &codex, "read-only"),
            (&antigravity, None, &codex, "read-only"),
        ];
        for (parent, mode, child, expected) in cases {
            let chosen = child_mode(parent, mode, child);
            assert_eq!(chosen, expected, "{mode:?} to {:?}", child.kind());
        }
    }
}
