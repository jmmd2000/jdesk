use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::json;

use super::{
    Alert, CancelTarget, ChatState, Clocks, Effect, Event, Limits, Look, OpenRequest, Phase,
    Refused, Stage, StartOptions, SteadyTime, Step, ToolRun, TurnState,
};
use crate::change::{
    ALLOWED_BY, Answer, Change, NewRequest, PromptEnd, RequestKind, SubagentChange, ToolCallChange,
    TurnClose, UsageChange, Write,
};
use crate::line::LinePlace;
use crate::mcp_use::{ServerCall, no_states};
use crate::record::{CancelStep, HoldReason, Table, TurnKind, TurnStatus};
use crate::standing_question::{answer_prompt_id, is_answer_prompt};
use crate::subagent_tools::SERVER_NAME;

const START_LIMIT: Duration = Duration::from_secs(60);
const CANCEL_LIMIT: Duration = Duration::from_secs(10);
const CLOSED_INPUT_LIMIT: Duration = Duration::from_secs(5);
/// How long a turn that the agent started may be silent before it counts as ended.
const LATE_TURN_SILENCE: Duration = Duration::from_secs(10);
/// How far the wall clock may run ahead of the steady clock between two ticks before it means that the PC slept.
const SLEEP_GAP_MILLISECONDS: i64 = 60_000;

/// Moves a chat on by one event. A refused event changes nothing.
pub fn step(
    state: &ChatState,
    event: Event,
    now: Clocks,
    limits: &Limits,
) -> Result<Step, Refused> {
    let is_stale = event
        .process()
        .is_some_and(|process| process != state.process || state.phase == Phase::Asleep);
    if is_stale {
        return Ok(Step {
            state: state.clone(),
            effects: Vec::new(),
        });
    }

    let mut chat = Chat {
        state: state.clone(),
        effects: Vec::new(),
        now,
        limits,
    };
    chat.take(event)?;

    let report = chat.state.report();
    if report != state.report() {
        chat.effects.push(Effect::Report(report));
    }
    Ok(Step {
        state: chat.state,
        effects: chat.effects,
    })
}

/// The chat in the middle of a step.
pub(super) struct Chat<'a> {
    pub(super) state: ChatState,
    pub(super) effects: Vec<Effect>,
    pub(super) now: Clocks,
    pub(super) limits: &'a Limits,
}

impl Chat<'_> {
    fn take(&mut self, event: Event) -> Result<(), Refused> {
        match event {
            Event::StartAsked(options) => self.start_asked(options)?,
            Event::SleepAsked => self.sleep_asked()?,
            Event::ScopeBusyChanged { busy, .. } => self.scope_busy_changed(busy),
            Event::Tick => self.tick(),
            Event::AgentReady { .. } => self.agent_ready(),
            Event::AgentFailed { reason, .. } => self.agent_failed(reason),
            Event::AgentExited { code, .. } => self.agent_exited(code),
            Event::Update { line, changes, .. } => self.update(line, changes),
            Event::RequestReceived { line, request, .. } => self.request_received(line, request),
            Event::TurnEnded { line, end, .. } => self.prompt_ended(line, end),
            Event::LateTurnEnded { .. } => self.late_turn_ended(),
            Event::SessionClear { .. } => self.session_clear(),
            Event::SessionTaken { .. } => self.session_taken(),
            Event::HandoverReady { text } => self.state.handover = Some(text),
            Event::PromptSubmitted {
                prompt_id,
                into_turn,
            } => self.prompt_submitted(prompt_id, into_turn),
            Event::MessageAnswered {
                prompt_id,
                is_accepted,
                ..
            } => self.message_answered(&prompt_id, is_accepted),
            Event::MessageNotSent { prompt_id } => self.message_answered(&prompt_id, false),
            Event::SummaryAsked { turn_id } => self.summary_asked(turn_id)?,
            Event::QueueReleased => {
                self.state.queue_held = None;
                self.send_next_prompt();
            }
            Event::QueueHeld(reason) => {
                self.state.queue_held = self.has_typed_prompts().then_some(reason);
            }
            Event::PromptRemoved { prompt_id } => self.prompt_removed(prompt_id)?,
            Event::CancelAsked(target) => self.cancel_asked(&target)?,
            Event::RequestAnswered { row_id, answer } => self.request_answered(row_id, answer)?,
        }
        Ok(())
    }

    // Starting and stopping

    fn start_asked(&mut self, options: StartOptions) -> Result<(), Refused> {
        if self.state.phase != Phase::Asleep {
            return Err(Refused::AlreadyAwake);
        }
        self.state.process += 1;
        self.state.phase = Phase::Starting { since: None };
        self.state.last_tick = Some(self.now);
        // The segment that is opened next says whether something goes before the first prompt.
        self.state.handover = None;
        self.state.is_shared = options.is_shared;
        self.write(None, vec![Change::LastError(None), no_states()]);
        self.effects.push(Effect::StartAgent {
            process: self.state.process,
            options,
        });
        Ok(())
    }

    fn agent_ready(&mut self) {
        if matches!(self.state.phase, Phase::Starting { .. }) {
            self.state.phase = Phase::Idle;
            self.start_summary();
            self.send_next_prompt();
        }
    }

    /// Sends what waits, if the chat is still free to. What it says holds for one prompt.
    fn session_clear(&mut self) {
        self.state.look = Look::Clear;
        self.send_next_prompt();
        self.state.look = Look::None;
    }

    fn session_taken(&mut self) {
        self.state.look = Look::None;
        if !self.state.queue.is_empty() {
            self.state.queue_held = Some(HoldReason::OpenElsewhere);
        }
        let is_starting = matches!(self.state.phase, Phase::Starting { .. });
        if is_starting {
            self.clean_up(HoldReason::OpenElsewhere);
        }
    }

    /// Whether a prompt can go now. When a look at the session has to come first, this asks for it.
    fn may_send(&mut self) -> bool {
        if !self.state.is_shared || self.state.look == Look::Clear {
            return true;
        }
        self.state.look = Look::Wanted;
        self.effects.push(Effect::CheckSession);
        false
    }

    fn agent_failed(&mut self, reason: String) {
        let is_wanted = self.state.is_wanted();
        self.clean_up(HoldReason::StartFailed);
        if !is_wanted {
            // The prompt that comes starts the agent again, and then the user reads why that fails.
            return;
        }
        self.write(None, vec![Change::LastError(Some(reason))]);
        self.effects.push(Effect::Alert(Alert::StartFailed));
    }

    fn agent_exited(&mut self, code: Option<i32>) {
        match self.state.phase {
            Phase::Starting { .. } => {
                let reason = match code {
                    Some(code) => format!("The agent stopped with exit code {code}."),
                    None => "The agent was stopped.".to_string(),
                };
                self.agent_failed(reason);
            }
            Phase::Stopping { .. } => self.clean_up(HoldReason::Cancelled),
            _ => {
                self.clean_up(HoldReason::AgentStopped);
                self.effects.push(Effect::Alert(Alert::AgentStopped));
            }
        }
    }

    fn sleep_asked(&mut self) -> Result<(), Refused> {
        let is_awake = matches!(self.state.phase, Phase::Starting { .. } | Phase::Idle);
        if !is_awake || self.state.is_working() {
            return Err(Refused::NotIdle);
        }
        self.effects.push(Effect::CloseSession);
        self.effects.push(Effect::CloseInput);
        self.clean_up(HoldReason::AgentStopped);
        Ok(())
    }

    /// Leaves the chat asleep, with nothing marked as running and nothing left in its scope.
    /// `reason` is why the waiting prompts are held, if there are any.
    fn clean_up(&mut self, reason: HoldReason) {
        if let Phase::Stopping { step, .. } = self.state.phase {
            // Written first, because the cut-short mark leaves alone a turn that has ended.
            let close = TurnClose {
                status: TurnStatus::Cancelled,
                stop_reason: None,
                error: None,
                cancel_step: Some(step),
            };
            let mut changes = self.drop_standing_questions();
            changes.push(Change::TurnClosed(close));
            self.write(None, changes);
        }
        let waits = self.keep_messages();
        self.write(None, waits);
        self.state.turn = None;
        self.write(None, vec![Change::CutShort]);
        self.effects.push(Effect::EndScope {
            process: self.state.process,
        });

        self.state.open_requests.clear();
        self.state.tools_left_running.clear();
        self.state.subagents.clear();
        self.state.subagents_running.clear();
        self.state.summary = None;
        self.state.scope_busy = false;
        self.state.look = Look::None;
        self.state.last_tick = None;
        self.state.phase = Phase::Asleep;
        self.hold_queue(reason);
    }

    // Prompts and turns

    /// A queue that is held already keeps its first reason.
    pub(super) fn hold_queue(&mut self, reason: HoldReason) {
        if self.has_typed_prompts() {
            self.state.queue_held.get_or_insert(reason);
        }
    }

    pub(super) fn has_typed_prompts(&self) -> bool {
        self.state.queue.iter().any(|id| !is_answer_prompt(id))
    }

    fn prompt_removed(&mut self, prompt_id: String) -> Result<(), Refused> {
        let is_going_in = self.state.going_in.contains_key(&prompt_id);
        if is_going_in || !self.state.queue.contains(&prompt_id) {
            return Err(Refused::PromptNotQueued);
        }
        self.state.queue.retain(|queued| *queued != prompt_id);
        let is_open_elsewhere = self.state.queue_held == Some(HoldReason::OpenElsewhere);
        if self.state.queue.is_empty() || !(is_open_elsewhere || self.has_typed_prompts()) {
            self.state.queue_held = None;
        }
        self.write(None, vec![Change::PromptRemoved { prompt_id }]);
        Ok(())
    }

    fn summary_asked(&mut self, turn_id: String) -> Result<(), Refused> {
        let is_free = matches!(self.state.phase, Phase::Starting { .. } | Phase::Idle);
        if !is_free || self.state.summary.is_some() || !self.state.open_requests.is_empty() {
            return Err(Refused::NotIdle);
        }
        self.state.summary = Some(turn_id);
        self.start_summary();
        Ok(())
    }

    /// Opens the turn that writes a summary, if one is asked for and the agent is ready.
    fn start_summary(&mut self) {
        if self.state.phase != Phase::Idle {
            return;
        }
        if let Some(turn_id) = self.state.summary.take() {
            self.send_prompt(turn_id, TurnKind::Summary);
        }
    }

    /// Sends the first waiting prompt, if the chat is free to. One that the user typed takes the place of an answer to
    /// what stands.
    pub(super) fn send_next_prompt(&mut self) {
        let Some(is_answer) = self.state.queue.first().map(|id| is_answer_prompt(id)) else {
            return;
        };
        let is_held = match self.state.queue_held {
            None => false,
            Some(HoldReason::OpenElsewhere) => true,
            Some(_) => !is_answer,
        };
        let is_free = self.state.phase == Phase::Idle
            && !is_held
            && self.state.summary.is_none()
            && self.state.going_in.is_empty()
            && self.state.open_requests.is_empty();
        if !is_free || !self.may_send() {
            return;
        }
        let prompt_id = self.state.queue.remove(0);
        let kind = if is_answer {
            TurnKind::Answer
        } else {
            let changes = self.drop_standing_questions();
            self.write(None, changes);
            TurnKind::Prompt
        };
        self.send_prompt(prompt_id, kind);
    }

    fn send_prompt(&mut self, prompt_id: String, kind: TurnKind) {
        let handover = self.state.handover.take();
        if let Some(text) = &handover {
            self.write(None, vec![Change::Handover(text.clone())]);
        }
        self.open_turn(prompt_id.clone(), kind, None);
        self.effects.push(Effect::SendPrompt {
            turn_id: prompt_id,
            handover,
        });
    }

    fn open_turn(&mut self, id: String, kind: TurnKind, line: Option<&LinePlace>) {
        self.state.turn = Some(TurnState {
            id,
            kind,
            last_update: self.now.steady,
            tools_running: BTreeMap::new(),
            stalled: false,
            agent_message_id: None,
        });
        self.state.phase = Phase::Running;
        self.write(line, vec![Change::TurnOpened(kind)]);
    }

    fn open_late_turn(&mut self, line: &LinePlace) {
        self.open_turn(line.row_id(Table::Turn), TurnKind::Late, Some(line));
    }

    /// Ends the open turn, then sends the next prompt if the turn ended well.
    fn close_turn(&mut self, close: TurnClose, line: Option<&LinePlace>, news: Vec<Change>) {
        let status = close.status;
        let mut changes = news;
        let ended_well = close.stop_reason.as_deref() == Some("end_turn");
        changes.extend(self.settle_messages(status == TurnStatus::Ended && ended_well));
        changes.extend(self.cancel_open_requests());
        if status == TurnStatus::Cancelled {
            changes.extend(self.drop_standing_questions());
        }
        changes.extend(self.let_go_of_tools(status));
        changes.push(Change::TurnClosed(close));
        self.write(line, changes);
        if status != TurnStatus::Cancelled {
            self.effects.push(Effect::Alert(Alert::TurnEnded(status)));
        }

        self.state.turn = None;
        self.state.phase = Phase::Idle;
        match status {
            TurnStatus::Ended => {}
            TurnStatus::Cancelled => self.hold_queue(HoldReason::Cancelled),
            _ => self.hold_queue(HoldReason::TurnFailed),
        }
        self.send_next_prompt();
    }

    /// Empties the turn's running tool calls. A cancel has stopped them, and the changes it gives say so.
    /// After any other end they may still run in the background.
    fn let_go_of_tools(&mut self, status: TurnStatus) -> Vec<Change> {
        let Some(turn) = &mut self.state.turn else {
            return Vec::new();
        };
        let tools = std::mem::take(&mut turn.tools_running).into_keys();
        if status == TurnStatus::Cancelled {
            self.state.subagents_running.clear();
            return tools.map(Change::ToolCallCancelled).collect();
        }
        self.state.tools_left_running.extend(tools);
        Vec::new()
    }

    fn update(&mut self, line: LinePlace, changes: Vec<Change>) {
        if self.state.phase == Phase::Idle
            && changes.iter().any(|change| self.opens_late_turn(change))
        {
            self.open_late_turn(&line);
        }

        for change in &changes {
            self.follow_step(change);
        }

        let mut changes = changes;
        if matches!(self.state.phase, Phase::Starting { .. }) {
            // A session opens with the agent's own choices. The chat's are set after that.
            changes.retain(|change| !matches!(change, Change::Chosen(_)));
        }
        for change in &changes {
            match change {
                Change::ToolCall(tool_call) => self.follow_tool_call(tool_call),
                Change::Subagent(subagent) => self.follow_subagent(subagent),
                Change::QuestionStands(_) => self.question_stands(&line),
                _ => {}
            }
        }
        changes.extend(self.note_news());
        self.write(Some(&line), changes);
    }

    /// Whether a change that arrives with no turn open is the agent starting to work by itself.
    /// An update to a tool call is not: it belongs to a call that an earlier turn started.
    fn opens_late_turn(&self, change: &Change) -> bool {
        match change {
            Change::Message(_) | Change::QuestionStands(_) => true,
            Change::ToolCall(tool_call) => {
                tool_call.starts_call && !self.state.tools_left_running.contains(&tool_call.key())
            }
            Change::Subagent(subagent) => {
                let session_id = &subagent.agent_session_id;
                subagent.is_running() && !self.state.subagents.contains(session_id)
            }
            _ => false,
        }
    }

    /// A question with no turn gets no row, so nobody could answer it.
    fn question_stands(&mut self, line: &LinePlace) {
        if self.state.turn.is_none() {
            return;
        }
        let row_id = line.row_id(Table::Question);
        self.state.standing_questions.insert(row_id);
        let alert = Alert::AnswerNeeded(RequestKind::Question);
        self.effects.push(Effect::Alert(alert));
    }

    fn follow_tool_call(&mut self, tool_call: &ToolCallChange) {
        let key = tool_call.key();
        let Some(is_running) = tool_call.is_running() else {
            return;
        };
        if self.state.tools_left_running.contains(&key) {
            if !is_running {
                self.state.tools_left_running.remove(&key);
            }
            return;
        }
        let Some(turn) = &mut self.state.turn else {
            return;
        };
        if is_running {
            let run = ToolRun {
                since: self.now.steady,
                marked_long: false,
            };
            turn.tools_running.entry(key).or_insert(run);
        } else {
            turn.tools_running.remove(&key);
        }
    }

    /// A subagent with no row is not followed. It gets one only while a turn is open.
    fn follow_subagent(&mut self, subagent: &SubagentChange) {
        let session_id = &subagent.agent_session_id;
        let is_new = !self.state.subagents.contains(session_id);
        if is_new && self.state.turn.is_none() {
            return;
        }
        self.state.subagents.insert(session_id.clone());
        if is_new && subagent.is_running() || subagent.state.as_deref() == Some("running") {
            self.state.subagents_running.insert(session_id.clone());
        } else if subagent.state.is_some() {
            self.state.subagents_running.remove(session_id);
        }
    }

    /// Restarts the turn's stall timer. Gives the change that clears a stalled mark.
    fn note_news(&mut self) -> Option<Change> {
        let turn = self.state.turn.as_mut()?;
        turn.last_update = self.now.steady;
        if !turn.stalled {
            return None;
        }
        turn.stalled = false;
        Some(Change::TurnStalled(false))
    }

    fn prompt_ended(&mut self, line: LinePlace, end: PromptEnd) {
        if !matches!(
            self.turn_kind(),
            Some(TurnKind::Prompt | TurnKind::Answer | TurnKind::Summary)
        ) {
            return;
        }
        // Some agents stop with `cancelled` when the user refuses a tool call.
        let ended_well = matches!(end.stop_reason.as_deref(), Some("end_turn" | "cancelled"));
        let status = match self.state.phase {
            Phase::Stopping { .. } => TurnStatus::Cancelled,
            _ if ended_well => TurnStatus::Ended,
            _ => TurnStatus::Failed,
        };

        let mut news = Vec::new();
        if end.tokens.is_some() {
            news.push(Change::Usage(UsageChange {
                tokens: end.tokens,
                ..UsageChange::default()
            }));
        }
        if !end.extra.is_empty() {
            news.push(Change::TurnExtra(end.extra));
        }
        let close = TurnClose {
            status,
            stop_reason: end.stop_reason,
            error: end.error,
            cancel_step: self.cancel_step(),
        };
        self.close_turn(close, Some(&line), news);
    }

    /// The agent may send its mark at the end of every turn. A turn that a prompt opened waits for the prompt's reply.
    fn late_turn_ended(&mut self) {
        self.note_mark();
        if self.turn_kind() != Some(TurnKind::Late) {
            return;
        }
        let cancel_step = self.cancel_step();
        let close = TurnClose {
            status: match cancel_step {
                Some(_) => TurnStatus::Cancelled,
                None => TurnStatus::Ended,
            },
            stop_reason: None,
            error: None,
            cancel_step,
        };
        self.close_turn(close, None, Vec::new());
    }

    fn turn_kind(&self) -> Option<TurnKind> {
        self.state.turn.as_ref().map(|turn| turn.kind)
    }

    fn cancel_step(&self) -> Option<CancelStep> {
        match self.state.phase {
            Phase::Stopping { step, .. } => Some(step),
            _ => None,
        }
    }

    // Requests

    /// The answer to a request that jdesk gives by itself.
    fn own_answer(&self, request: &NewRequest) -> Option<Answer> {
        let is_wait = request
            .server_call
            .as_ref()
            .is_some_and(ServerCall::is_own_wait);
        if !self.limits.allows_own_wait || !is_wait {
            return None;
        }
        request.allow_once()
    }

    fn request_received(&mut self, line: LinePlace, mut request: Box<NewRequest>) {
        let row_id = line.row_id(request.kind.table());
        let kind = request.kind;
        let request_id = request.request_id.clone();
        let can_wait = match self.state.phase {
            Phase::Starting { .. } | Phase::Stopping { .. } => false,
            Phase::Idle => {
                self.open_late_turn(&line);
                true
            }
            _ => true,
        };

        if let Some(tool_call) = &request.tool_call {
            self.follow_step(&Change::ToolCall(tool_call.clone()));
            self.follow_tool_call(tool_call);
        }
        let own_answer = self.own_answer(&request).filter(|_| can_wait);
        if own_answer.is_some() {
            request
                .extra
                .insert(ALLOWED_BY.to_string(), json!(SERVER_NAME));
        }
        let mut changes = vec![Change::RequestOpened(request)];
        if let Some(answer) = own_answer {
            self.effects.push(Effect::SendAnswer {
                kind,
                request_id,
                answer: answer.clone(),
            });
            changes.push(Change::RequestAnswered {
                row_id,
                kind,
                answer,
            });
            changes.extend(self.note_news());
            self.write(Some(&line), changes);
            return;
        }
        if can_wait {
            changes.extend(self.note_news());
            self.write(Some(&line), changes);
            let open = OpenRequest { kind, request_id };
            self.state.open_requests.insert(row_id, open);
            self.effects.push(Effect::Alert(Alert::AnswerNeeded(kind)));
            return;
        }

        self.effects.push(Effect::SendAnswer {
            kind,
            request_id,
            answer: Answer::Cancelled,
        });
        // With no turn there is no place for the request's row.
        if self.state.turn.is_some() {
            changes.push(Change::RequestAnswered {
                row_id,
                kind,
                answer: Answer::Cancelled,
            });
            self.write(Some(&line), changes);
        }
    }

    fn request_answered(&mut self, row_id: String, answer: Answer) -> Result<(), Refused> {
        if self.state.standing_questions.contains(&row_id) {
            return self.standing_question_answered(row_id, answer);
        }
        let request = self
            .state
            .open_requests
            .get(&row_id)
            .ok_or(Refused::RequestNotOpen)?
            .clone();
        if !answer.fits(request.kind) {
            return Err(Refused::AnswerDoesNotFit);
        }
        self.state.open_requests.remove(&row_id);
        self.effects.push(Effect::SendAnswer {
            kind: request.kind,
            request_id: request.request_id,
            answer: answer.clone(),
        });
        let mut changes = vec![Change::RequestAnswered {
            row_id,
            kind: request.kind,
            answer,
        }];
        changes.extend(self.note_news());
        self.write(None, changes);
        Ok(())
    }

    /// The answer goes out as the next prompt. An answer with nothing in it closes the question and sends nothing.
    fn standing_question_answered(
        &mut self,
        row_id: String,
        answer: Answer,
    ) -> Result<(), Refused> {
        if !answer.fits(RequestKind::Question) {
            return Err(Refused::AnswerDoesNotFit);
        }
        self.state.standing_questions.remove(&row_id);
        let is_filled = matches!(answer, Answer::Filled { .. });
        let answer = if is_filled { answer } else { Answer::Cancelled };
        let prompt_id = answer_prompt_id(&row_id);
        let answered = Change::RequestAnswered {
            row_id,
            kind: RequestKind::Question,
            answer,
        };
        self.write(None, vec![answered]);
        if is_filled {
            let waits = &mut self.state.queue;
            let place = waits.iter().take_while(|id| is_answer_prompt(id)).count();
            waits.insert(place, prompt_id);
            self.send_next_prompt();
        }
        Ok(())
    }

    /// Closes the questions that stand, and takes back the answers that wait to be sent. Gives the changes that say so.
    fn drop_standing_questions(&mut self) -> Vec<Change> {
        let questions = std::mem::take(&mut self.state.standing_questions);
        let cancelled = questions.into_iter().map(|row_id| Change::RequestAnswered {
            row_id,
            kind: RequestKind::Question,
            answer: Answer::Cancelled,
        });
        let queue = std::mem::take(&mut self.state.queue);
        let (answers, typed) = queue.into_iter().partition(|id| is_answer_prompt(id));
        self.state.queue = typed;
        let answers: Vec<String> = answers;
        let taken_back = answers
            .into_iter()
            .map(|prompt_id| Change::PromptRemoved { prompt_id });
        cancelled.chain(taken_back).collect()
    }

    /// Answers each open request as cancelled. Gives the changes that write the answers.
    fn cancel_open_requests(&mut self) -> Vec<Change> {
        let mut changes = Vec::new();
        for (row_id, request) in std::mem::take(&mut self.state.open_requests) {
            self.effects.push(Effect::SendAnswer {
                kind: request.kind,
                request_id: request.request_id,
                answer: Answer::Cancelled,
            });
            changes.push(Change::RequestAnswered {
                row_id,
                kind: request.kind,
                answer: Answer::Cancelled,
            });
        }
        changes
    }

    // Scope and cancel

    fn scope_busy_changed(&mut self, busy: bool) {
        let has_ended = self.state.scope_busy && !busy;
        self.state.scope_busy = busy;
        if !busy {
            self.state.tools_left_running.clear();
        }
        if has_ended && self.state.phase == Phase::Idle {
            self.effects
                .push(Effect::Alert(Alert::BackgroundCommandEnded));
        }
    }

    fn cancel_asked(&mut self, target: &CancelTarget) -> Result<(), Refused> {
        match (&self.state.phase, target) {
            (Phase::Running, CancelTarget::Turn(id)) if self.is_open_turn(id) => {
                let changes = self.cancel_open_requests();
                self.write(None, changes);
                self.effects.push(Effect::SendCancel);
                self.stop(CancelStep::CancelSent);
                Ok(())
            }
            (Phase::Idle, CancelTarget::BackgroundWork) if self.state.has_background_work() => {
                let changes = self.drop_standing_questions();
                self.write(None, changes);
                self.clean_up(HoldReason::Cancelled);
                Ok(())
            }
            (Phase::Idle | Phase::Asleep, CancelTarget::BackgroundWork)
                if !self.state.standing_questions.is_empty() =>
            {
                let changes = self.drop_standing_questions();
                self.write(None, changes);
                self.send_next_prompt();
                Ok(())
            }
            _ => Err(Refused::NothingToCancel),
        }
    }

    fn is_open_turn(&self, id: &str) -> bool {
        self.state.turn.as_ref().is_some_and(|turn| turn.id == id)
    }

    fn stop(&mut self, step: CancelStep) {
        self.state.phase = Phase::Stopping {
            step,
            since: self.now.steady,
        };
    }

    // Time

    fn tick(&mut self) {
        if self.state.phase == Phase::Asleep {
            return;
        }
        let slept = self.state.last_tick.is_some_and(|last| {
            let wall = self.now.wall.0.saturating_sub(last.wall.0);
            let steady = self.now.steady.0.saturating_sub(last.steady.0);
            wall.saturating_sub(steady) > SLEEP_GAP_MILLISECONDS
        });
        self.state.last_tick = Some(self.now);
        if slept {
            self.pc_slept();
            return;
        }

        match self.state.phase {
            // The effects of a step can take long, so the start may be younger than the step that asked for it.
            Phase::Starting { since: None } => {
                self.state.phase = Phase::Starting {
                    since: Some(self.now.steady),
                };
            }
            Phase::Starting { since: Some(since) } if self.has_passed(START_LIMIT, since) => {
                let seconds = START_LIMIT.as_secs();
                self.agent_failed(format!("The agent did not start in {seconds} seconds."));
            }
            Phase::Stopping {
                step: CancelStep::CancelSent,
                since,
            } if self.has_passed(CANCEL_LIMIT, since) => self.cancel_limit_passed(),
            Phase::Stopping {
                step: CancelStep::InputClosed,
                since,
            } if self.has_passed(CLOSED_INPUT_LIMIT, since) => self.clean_up(HoldReason::Cancelled),
            Phase::Running => self.tick_turn(),
            Phase::Idle => self.give_up_on_answers(),
            _ => {}
        }
    }

    /// Nothing says that a late turn has ended when the agent sends no mark. With no tool call left running,
    /// it counts as ended by the cancel.
    fn cancel_limit_passed(&mut self) {
        let has_quietly_ended = self.state.turn.as_ref().is_some_and(|turn| {
            self.late_turn_has_no_mark(turn.kind) && turn.tools_running.is_empty()
        });
        if has_quietly_ended {
            self.late_turn_ended();
            return;
        }
        self.effects.push(Effect::CloseInput);
        self.stop(CancelStep::InputClosed);
    }

    fn late_turn_has_no_mark(&self, kind: TurnKind) -> bool {
        kind == TurnKind::Late && !self.limits.agent_marks_late_turn_end
    }

    /// Restarts every timer, so that none fires for the time the PC slept. The turn goes on.
    fn pc_slept(&mut self) {
        let now = self.now.steady;
        match &mut self.state.phase {
            Phase::Starting { since } => *since = Some(now),
            Phase::Stopping { since, .. } => *since = now,
            _ => {}
        }
        for message in self.state.going_in.values_mut() {
            if let Stage::Overtaken { since, .. } = &mut message.stage {
                *since = now;
            }
        }
        if let Some(turn) = &mut self.state.turn {
            turn.last_update = now;
            self.write(None, vec![Change::TurnSlept]);
        }
    }

    fn tick_turn(&mut self) {
        let Some(turn) = &self.state.turn else {
            return;
        };
        let is_asking = !self.state.open_requests.is_empty();
        let has_tools = !turn.tools_running.is_empty();
        let is_silent = !is_asking && self.has_passed(LATE_TURN_SILENCE, turn.last_update);
        let has_no_news = !is_asking && self.has_passed(self.limits.stall, turn.last_update);

        // The mark of a late turn's end may never come, and the queue waits until the turn is closed.
        let is_late = turn.kind == TurnKind::Late;
        let ends_by_silence = self.late_turn_has_no_mark(turn.kind) && is_silent && !has_tools;
        if ends_by_silence || (is_late && has_no_news) {
            self.late_turn_ended();
            return;
        }
        if has_no_news && !has_tools && !turn.stalled {
            if let Some(turn) = &mut self.state.turn {
                turn.stalled = true;
            }
            self.write(None, vec![Change::TurnStalled(true)]);
            self.effects.push(Effect::Alert(Alert::TurnStalled));
            return;
        }
        self.mark_long_running_tools();
    }

    fn mark_long_running_tools(&mut self) {
        let now = self.now.steady;
        let limit = self.limits.long_running;
        let Some(turn) = &mut self.state.turn else {
            return;
        };
        let mut changes = Vec::new();
        for (key, run) in &mut turn.tools_running {
            if !run.marked_long && now.since(run.since) >= limit {
                run.marked_long = true;
                changes.push(Change::ToolCallLongRunning(key.clone()));
            }
        }
        self.write(None, changes);
    }

    pub(super) fn has_passed(&self, limit: Duration, since: SteadyTime) -> bool {
        self.now.steady.since(since) >= limit
    }

    /// Adds a write for the open turn. No changes make no write.
    pub(super) fn write(&mut self, line: Option<&LinePlace>, changes: Vec<Change>) {
        if changes.is_empty() {
            return;
        }
        self.effects.push(Effect::Write(Write {
            turn_id: self.state.turn.as_ref().map(|turn| turn.id.clone()),
            line: line.cloned(),
            at: self.now.wall.0,
            changes,
        }));
    }
}
