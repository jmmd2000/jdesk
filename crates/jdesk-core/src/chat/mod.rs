//! One chat's state, and the rules that move it.
//!
//! `step` takes a state, an event and the time, and gives a new state and the effects to carry out. It does no input or
//! output and reads no clock.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::change::{Answer, Change, NewRequest, PromptEnd, RequestKind, ToolKey, Write};
use crate::line::LinePlace;
use crate::record::{CancelStep, ChatStatus, HoldReason, TurnKind, TurnStatus};
use crate::standing_question::is_answer_prompt;

pub use rules::step;

/// Milliseconds on a clock that never jumps. It stands still while the PC sleeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SteadyTime(pub i64);

impl SteadyTime {
    pub(crate) fn since(self, earlier: SteadyTime) -> Duration {
        Duration::from_millis(u64::try_from(self.0.saturating_sub(earlier.0)).unwrap_or(0))
    }
}

/// UTC milliseconds. This clock jumps when the PC wakes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WallTime(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clocks {
    pub steady: SteadyTime,
    pub wall: WallTime,
}

/// What the rules take from the helper's settings and from the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// How long a turn may go with no news before it is marked as stalled.
    pub stall: Duration,
    /// How long a tool call may run before it is marked as long-running.
    pub long_running: Duration,
    /// Whether the agent marks the end of a turn it started by itself. If not, such a turn ends after a silence.
    pub agent_marks_late_turn_end: bool,
    /// Whether jdesk allows a call to its own tool that waits for subagents. Only while the chat has that server, and no
    /// other one with its name.
    #[serde(default)]
    pub allows_own_wait: bool,
    /// Whether the agent takes a message into a turn that runs.
    #[serde(default)]
    pub takes_messages: bool,
    /// See `Agent::keeps_messages_for_requests`.
    #[serde(default)]
    pub keeps_messages_for_requests: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatState {
    pub phase: Phase,
    /// The number of the chat's newest agent process. It goes up at every start.
    pub process: u32,
    /// Set exactly when the phase is `Running` or `Stopping`.
    pub turn: Option<TurnState>,
    /// The approvals and questions that wait for an answer, by row ID.
    pub open_requests: BTreeMap<String, OpenRequest>,
    /// The questions that wait for an answer and have no request, by row ID. They outlive their turn and the agent's
    /// process, and they don't keep the chat awake.
    pub standing_questions: BTreeSet<String>,
    /// The IDs of the prompts that wait to be sent, in order. The answers to standing questions come first, and are
    /// never held.
    pub queue: Vec<String>,
    /// The prompts of the queue that were handed to the turn that runs, by ID. Each one stays in the queue until the agent
    /// has surely taken it.
    pub going_in: BTreeMap<String, GoingIn>,
    /// Set when prompts were waiting as a turn ended badly or the agent stopped. They then wait for the user.
    pub queue_held: Option<HoldReason>,
    /// The ID of the turn that writes a summary, until that turn opens.
    pub summary: Option<String>,
    /// What a new session is told before its first prompt.
    pub handover: Option<String>,
    /// True when another program can have the chat's session. Each prompt then waits for a look at it.
    pub is_shared: bool,
    pub look: Look,
    /// True while the chat's scope holds a process that is neither the agent nor one of its MCP servers.
    pub scope_busy: bool,
    /// The tool calls that were still running when their turn ended.
    pub tools_left_running: BTreeSet<ToolKey>,
    /// The session IDs of the subagents that have a row.
    pub subagents: BTreeSet<String>,
    /// Those that are still at work. One can outlive the turn that started it.
    pub subagents_running: BTreeSet<String>,
    pub last_tick: Option<Clocks>,
}

impl ChatState {
    /// The state of a chat with no agent process. The prompts in its queue are held, for the reason that is given.
    pub fn asleep(queue: Vec<String>, reason: HoldReason) -> ChatState {
        ChatState {
            phase: Phase::Asleep,
            process: 0,
            turn: None,
            open_requests: BTreeMap::new(),
            standing_questions: BTreeSet::new(),
            queue_held: queue
                .iter()
                .any(|id| !is_answer_prompt(id))
                .then_some(reason),
            queue,
            going_in: BTreeMap::new(),
            summary: None,
            handover: None,
            is_shared: false,
            look: Look::None,
            scope_busy: false,
            tools_left_running: BTreeSet::new(),
            subagents: BTreeSet::new(),
            subagents_running: BTreeSet::new(),
            last_tick: None,
        }
    }

    /// Whether something is under way. A working chat is never put to sleep.
    pub fn is_working(&self) -> bool {
        self.turn.is_some()
            || !self.open_requests.is_empty()
            || self.has_background_work()
            || (matches!(self.phase, Phase::Starting { .. }) && self.is_wanted())
    }

    /// Whether something waits for the agent. A start with nothing that waits is ahead of a prompt that the user types.
    fn is_wanted(&self) -> bool {
        !self.queue.is_empty() || self.summary.is_some()
    }

    /// Whether everything waits for an answer of the user's.
    fn is_waiting(&self) -> bool {
        !self.open_requests.is_empty() && !self.has_background_work()
    }

    /// Whether a command or a subagent runs that needs no turn to be open.
    fn has_background_work(&self) -> bool {
        self.scope_busy || !self.subagents_running.is_empty()
    }

    fn report(&self) -> Report {
        Report {
            is_asleep: self.phase == Phase::Asleep,
            is_working: self.is_working() || self.look == Look::Wanted,
            is_waiting: self.is_waiting(),
            status: self.status(),
            queue_held: self.queue_held,
        }
    }

    fn status(&self) -> ChatStatus {
        let asks = |kind| self.open_requests.values().any(|open| open.kind == kind);
        if matches!(self.phase, Phase::Stopping { .. }) {
            ChatStatus::Stopping
        } else if asks(RequestKind::Approval) {
            ChatStatus::Approval
        } else if asks(RequestKind::Question) || !self.standing_questions.is_empty() {
            ChatStatus::Question
        } else if matches!(self.phase, Phase::Starting { .. }) && self.is_wanted() {
            ChatStatus::Starting
        } else if self.is_working() || self.look == Look::Wanted {
            ChatStatus::Working
        } else {
            ChatStatus::Idle
        }
    }
}

/// Whether a look at a session that is shared says that the next prompt can go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    None,
    /// A prompt waits for it.
    Wanted,
    Clear,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    Asleep,
    /// `since` is the first tick after the start was carried out.
    Starting {
        since: Option<SteadyTime>,
    },
    Idle,
    Running,
    Stopping {
        step: CancelStep,
        since: SteadyTime,
    },
}

/// What to set in the session before the agent counts as ready. Without a model or an effort, the agent's own choice stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartOptions {
    pub mode: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Whether another program can have the session too.
    #[serde(default)]
    pub is_shared: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnState {
    pub id: String,
    pub kind: TurnKind,
    pub last_update: SteadyTime,
    pub tools_running: BTreeMap<ToolKey, ToolRun>,
    pub stalled: bool,
    /// The agent's ID of the message that it wrote last.
    pub agent_message_id: Option<String>,
}

/// A prompt on its way into a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoingIn {
    pub turn_id: String,
    pub stage: Stage,
    /// The agent takes it only once it has finished what it does, because a request was open.
    pub waits_for_mark: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// The agent has not answered yet.
    Asked,
    /// The turn has ended and the agent has still not answered.
    Overtaken {
        since: SteadyTime,
        /// Whether a turn that got the message has surely taken it.
        ended_well: bool,
    },
    /// The agent has it, and takes it at its next step.
    Accepted {
        /// The message that the agent was writing then, or the first after that.
        agent_message_id: Option<String>,
        /// Whether something has ended since, so that what comes next is a new step.
        has_step_ended: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolRun {
    pub since: SteadyTime,
    pub marked_long: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenRequest {
    pub kind: RequestKind,
    /// The JSON-RPC ID the answer goes back to.
    pub request_id: Value,
}

/// Something that happened to the chat. An event with a process number is dropped when that process is not the
/// chat's newest one, or when the chat is asleep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Event {
    StartAsked(StartOptions),
    SleepAsked,
    ScopeBusyChanged {
        process: u32,
        busy: bool,
    },
    /// Comes once a second.
    Tick,

    /// The session is open and has the chat's mode, model and effort.
    AgentReady {
        process: u32,
    },
    /// Comes too when the agent refuses the mode, so that no prompt goes out in another one.
    AgentFailed {
        process: u32,
        reason: String,
    },
    AgentExited {
        process: u32,
        code: Option<i32>,
    },
    #[serde(skip_deserializing)]
    Update {
        process: u32,
        line: LinePlace,
        changes: Vec<Change>,
    },
    #[serde(skip_deserializing)]
    RequestReceived {
        process: u32,
        line: LinePlace,
        request: Box<NewRequest>,
    },
    /// The reply to a prompt.
    #[serde(skip_deserializing)]
    TurnEnded {
        process: u32,
        line: LinePlace,
        end: PromptEnd,
    },
    /// The agent's mark for the end of a turn it started by itself.
    #[serde(skip_deserializing)]
    LateTurnEnded {
        process: u32,
        line: LinePlace,
    },

    /// No other program has the session, and the agent knows everything in it. Comes after `Effect::CheckSession`.
    SessionClear {
        process: u32,
    },
    /// Another program has the session, or nothing could tell. No prompt goes out.
    SessionTaken {
        process: u32,
    },

    /// The session is new and knows nothing of what was said before.
    HandoverReady {
        text: String,
    },

    /// Comes after the prompt is saved as a queued prompt with this ID. For the answer to a standing question, the queued
    /// prompt is saved before `RequestAnswered` instead.
    PromptSubmitted {
        prompt_id: String,
        /// Whether it is for the turn that runs, if the agent can take it.
        #[serde(default)]
        into_turn: bool,
    },
    /// The agent's answer to a message for the turn that runs.
    MessageAnswered {
        process: u32,
        line: LinePlace,
        prompt_id: String,
        is_accepted: bool,
    },
    /// The message for the turn that runs was not handed to the agent.
    MessageNotSent {
        prompt_id: String,
    },
    /// The agent was to write a summary of the chat, in a turn with this ID. Only a trace from before migration 27 has
    /// this event, and one from before migration 25 has it by the other name.
    #[serde(alias = "NoteAsked")]
    SummaryAsked {
        turn_id: String,
    },
    QueueReleased,
    /// Keeps the prompts that wait from going out, whatever they were held for before.
    QueueHeld(HoldReason),
    PromptRemoved {
        prompt_id: String,
    },
    /// Names what to cancel, because the chat may have moved on to other work by the time this comes.
    CancelAsked(CancelTarget),
    RequestAnswered {
        row_id: String,
        answer: Answer,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CancelTarget {
    /// The open turn, by its ID.
    Turn(String),
    /// The commands and subagents that still run with no turn open, and the questions that stand.
    BackgroundWork,
}

impl Event {
    /// The line of the agent that made the event. `None` for one of the helper's own.
    pub fn line(&self) -> Option<&LinePlace> {
        match self {
            Event::Update { line, .. }
            | Event::RequestReceived { line, .. }
            | Event::TurnEnded { line, .. }
            | Event::LateTurnEnded { line, .. }
            | Event::MessageAnswered { line, .. } => Some(line),
            _ => None,
        }
    }

    /// The agent process the event is about.
    fn process(&self) -> Option<u32> {
        match self {
            Event::ScopeBusyChanged { process, .. }
            | Event::AgentReady { process }
            | Event::SessionClear { process }
            | Event::SessionTaken { process }
            | Event::AgentFailed { process, .. }
            | Event::AgentExited { process, .. }
            | Event::Update { process, .. }
            | Event::RequestReceived { process, .. }
            | Event::TurnEnded { process, .. }
            | Event::LateTurnEnded { process, .. }
            | Event::MessageAnswered { process, .. } => Some(*process),
            Event::StartAsked(_)
            | Event::SleepAsked
            | Event::Tick
            | Event::HandoverReady { .. }
            | Event::PromptSubmitted { .. }
            | Event::MessageNotSent { .. }
            | Event::SummaryAsked { .. }
            | Event::QueueReleased
            | Event::QueueHeld(_)
            | Event::PromptRemoved { .. }
            | Event::CancelAsked(_)
            | Event::RequestAnswered { .. } => None,
        }
    }
}

/// Something to do in the outside world. Effects are carried out in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    StartAgent {
        process: u32,
        options: StartOptions,
    },
    /// Finds out whether the next prompt can go. `SessionClear` or `SessionTaken` follows.
    CheckSession,
    CloseSession,
    CloseInput,
    /// Ends the scope of this process, with everything still in it. A newer process has a scope of its own.
    EndScope {
        process: u32,
    },
    /// Sends the prompt that opened this turn. The write before it saved the text as the turn's first message.
    SendPrompt {
        turn_id: String,
        /// What goes in front of the prompt.
        handover: Option<String>,
    },
    /// Hands a waiting prompt to the turn that runs. `MessageAnswered` or `MessageNotSent` follows.
    SendIntoTurn {
        prompt_id: String,
    },
    SendCancel,
    SendAnswer {
        kind: RequestKind,
        request_id: Value,
        answer: Answer,
    },
    Write(Write),
    Alert(Alert),
    /// Comes last in a step that changed something in the report.
    Report(Report),
}

/// What the rest of the helper and the chat's row need to know of its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub is_asleep: bool,
    pub is_working: bool,
    /// A working chat that does nothing until the user answers.
    pub is_waiting: bool,
    pub status: ChatStatus,
    pub queue_held: Option<HoldReason>,
}

/// News for the user, who may not have the chat open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alert {
    AnswerNeeded(RequestKind),
    TurnEnded(TurnStatus),
    TurnStalled,
    StartFailed,
    AgentStopped,
    BackgroundCommandEnded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub state: ChatState,
    pub effects: Vec<Effect>,
}

/// Why an event was turned down. It changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("the chat is already awake")]
    AlreadyAwake,
    #[error("the chat is not idle")]
    NotIdle,
    #[error("the work to cancel no longer runs")]
    NothingToCancel,
    #[error("the request no longer waits for an answer")]
    RequestNotOpen,
    #[error("the prompt no longer waits in the queue")]
    PromptNotQueued,
    #[error("the answer does not fit the request")]
    AnswerDoesNotFit,
}
