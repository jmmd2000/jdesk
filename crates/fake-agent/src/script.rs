//! What a script file says.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

/// What the agent does, as a script file has it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    /// The state that `auth/status` answers with. With none, the agent does not know the method.
    pub sign_in: Option<String>,
    /// Answers `authenticate` and `session/new` as an agent whose stored sign-in no longer works.
    #[serde(default)]
    pub refuses_sign_in: bool,
    /// Exits with this code as soon as it is spoken to.
    pub exit_at_start: Option<i32>,
    /// Answers `session/resume` as an agent whose session no longer exists.
    #[serde(default)]
    pub forgets_sessions: bool,
    /// Exits in the middle of a `session/resume` while the file `crash` is in the working folder.
    #[serde(default)]
    pub crashes_at_resume: bool,
    /// Refuses `session/new` with an error that repeats what it was sent.
    #[serde(default)]
    pub refuses_sessions: bool,
    #[serde(default)]
    pub refuses_mode: bool,
    /// The reply to `quota/status`. An agent without one does not know the request.
    pub quota: Option<Value>,
    /// Never answers a new model or effort level.
    #[serde(default)]
    pub ignores_options: bool,
    pub plan: Option<String>,
    pub extra_model: Option<String>,
    pub recommended_effort: Option<String>,
    #[serde(default)]
    pub empty_models: bool,
    /// The slash commands, which are sent once a session is open.
    pub commands: Option<Value>,
    /// What becomes of a message for the turn that runs. An agent without it does not know the request.
    pub messages: Option<Messages>,
    /// Goes on after its input is closed.
    #[serde(default)]
    pub ignores_closed_input: bool,
    /// The sessions that other programs made. With none, the agent knows no method that is about them.
    pub sessions: Option<Vec<Session>>,
    /// The agents that give a session's history without opening it. Any other has to load a session.
    #[serde(default)]
    pub reads_sessions: Vec<String>,
    /// What each prompt does, by the prompt's text.
    #[serde(default)]
    pub prompts: BTreeMap<String, Vec<Step>>,
    /// What any other prompt does. With none, it is refused.
    pub other_prompts: Option<Vec<Step>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Messages {
    Taken,
    Refused,
}

/// A session of another program. The cursor of a read is the number of updates that it has given.
///
/// An agent that resumes it knows the updates of that moment. Each turn that ends writes those and its own in their place,
/// so what another program has added since is lost, as with an agent that has no lock.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub id: String,
    /// The agent that has it.
    pub agent: String,
    pub folder: String,
    pub title: Option<String>,
    pub updated_at: String,
    #[serde(default)]
    pub updates: Vec<Value>,
    /// What another program adds to it just after this process has loaded it.
    pub later: Option<Later>,
    /// What its last reply ran on.
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Can only be read from the start.
    #[serde(default)]
    pub forgets_cursors: bool,
    /// Another program has it open, and the agent refuses a second one.
    #[serde(default)]
    pub is_locked: bool,
    /// Can't be read, for a reason of the agent's own.
    #[serde(default)]
    pub is_broken: bool,
    /// Is listed but can't be opened or read any more.
    #[serde(default)]
    pub is_gone: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Later {
    pub updated_at: String,
    pub updates: Vec<Value>,
}

/// One thing the agent does for a prompt. Steps after `end` or `fail` run with no prompt open.
/// A prompt whose steps have neither never returns.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Sends this update.
    Update(Value),
    /// Sends a message that is about no session.
    Notify {
        method: String,
        params: Value,
    },
    /// Sends a request, waits for its answer and says the answer in a message.
    Ask {
        method: String,
        params: Value,
    },
    /// Writes a file in the folder that `JDESK_ARTEFACTS` names.
    WriteArtefact {
        path: String,
        text: String,
    },
    /// Repeats the MCP servers it was given: in a message, in the output of a tool call and in its error output.
    TellServers,
    /// Calls a tool of jdesk's own MCP server and says what it gave. In the arguments, `$1` is the ID in the answer to the
    /// first call that gave one, `$2` that of the second, and so on.
    CallTool {
        tool: String,
        arguments: Value,
    },
    /// Waits for some milliseconds.
    Wait(u64),
    WaitForCancel,
    /// Waits until the turn has been given a message.
    WaitForMessage,
    /// Leaves a process running in the background for some seconds.
    LeaveRunning(u64),
    /// Replies to the prompt with this result.
    End(Value),
    /// Replies to the prompt with this error.
    Fail(Value),
    Exit(i32),
}
