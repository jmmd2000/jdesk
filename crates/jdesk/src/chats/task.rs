//! The task of one chat. It feeds events to the chat's rules and carries out the effects in order.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::FutureExt;
use jdesk_core::agent::{Agent, OpenCheck, asks_for_sign_in};
use jdesk_core::change::{Answer, Change, RecordWrite};
use jdesk_core::chat::{
    CancelTarget, ChatState, Clocks, Effect, Event, Limits, Phase, Refused, Report, StartOptions,
    step,
};
use jdesk_core::handover::{LONGEST_HANDOVER, Reason, handover_text};
use jdesk_core::introduction::introduction;
use jdesk_core::line::LinePlace;
use jdesk_core::mcp_use::{StartedServer, has_own_name};
use jdesk_core::options::OptionKind;
use jdesk_core::record::{Chat, HoldReason, OutsideSession, Patch, Segment, SegmentSource, Table};
use jdesk_core::recorder::Recorder;
use jdesk_core::replay::OwnEvent;
use jdesk_core::subagent_tools::SERVER_NAME;
use jdesk_store::{ResumePoint, Trace, TraceFiles, mark_trace_lost};
use serde_json::{Map, Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use super::callers::CallerPass;
use super::error::ChatError;
use super::handover::{self, NewAgent};
use super::introducing::{Introducing, hash_of, is_command};
use super::outside;
use super::plan_check;
use super::prompt::Prompt;
use super::quota_reply::QuotaReply;
use super::rebuild;
use super::summaries;
use super::{Services, patch};
use crate::acp::{self, AgentError, Connection, FromAgent, LineLog, RunningAgent};
use crate::clock;
use crate::error::HelperError;
use crate::random;
use crate::scope::{self, ScopeWatch};
use crate::servers::HandedServers;

/// The variable that names the chat's artefacts folder to its agent and to what the agent runs.
const ARTEFACTS_VARIABLE: &str = "JDESK_ARTEFACTS";
/// How long a tool call may run before it is marked as long-running.
const LONG_RUNNING: Duration = Duration::from_secs(15 * 60);
/// How long an agent may take to answer a new model, effort level or mode.
const OPTION_LIMIT: Duration = Duration::from_secs(10);
/// How many of an agent's events may wait. More hold the agent up until the chat has caught up.
const EVENT_ROOM: usize = 256;
/// The place in the queue of a prompt that goes before every one that the user typed. Theirs count from 1.
const BEFORE_QUEUE: i64 = 0;

pub type Reply = oneshot::Sender<Result<(), ChatError>>;

/// What the rest of the helper asks of a chat.
pub enum Request {
    /// Comes once a second.
    Tick,
    /// Go to sleep, if there is nothing to do.
    Sleep,
    Prompt {
        prompt: Prompt,
        /// Whether it is for the turn that runs.
        into_turn: bool,
        reply: Reply,
    },
    /// Start the agent of a chat that sleeps, ahead of a prompt that the user types.
    WakeAhead {
        reply: Reply,
    },
    /// Send the first prompt of a chat that was prepared for it. Refused when its agent no longer runs.
    StartPrepared {
        project_id: Option<String>,
        /// What goes to the agent in front of the prompt.
        handover: Option<String>,
        prompt: Prompt,
        reply: Reply,
    },
    ReleaseQueue {
        reply: Reply,
    },
    /// Send the prompt that a subagent in another agent was started with. The chat has its place. Nothing happens when it
    /// was cancelled or sent by the user meanwhile.
    StartAsChild {
        reply: Reply,
    },
    /// Say on the chat why its prompt did not go out.
    ChildNotStarted {
        reason: String,
        reply: Reply,
    },
    /// Cancel the turn, or keep the prompt of a subagent that has not got to it from going out.
    CancelAsChild {
        reply: Reply,
    },
    SetOption {
        option: OptionKind,
        value: String,
        reply: Reply,
    },
    /// Answer a question that has no request, with a prompt that carries the answer.
    AnswerWithPrompt {
        question_id: String,
        answer: Answer,
        prompt: Prompt,
        reply: Reply,
    },
    /// Go on with another agent. Refused while the chat has work to do, and when the text is not the one of the preview.
    HandOver {
        to: NewAgent,
        preview_id: String,
        reply: Reply,
    },
    /// Bring in what other programs have added to the chat's session. A chat that works is left as it is.
    BringIn {
        /// Also when the agent's time for the session has not changed.
        is_forced: bool,
        /// Why the helper looks on its own. `None` when the user asked for it.
        reason: Option<super::Reason>,
        reply: Reply,
    },
    /// Take the model and the effort level that the session last ran on. A chat that works is left as it is.
    NoteToldOptions {
        reply: Reply,
    },
    /// Go on in a copy of the session. Refused while the chat has work to do.
    Fork {
        reply: Reply,
    },
    /// Make the chat's rows again from its trace.
    Rebuild {
        reply: Reply,
    },
    /// Go to sleep and do nothing more until `release` is dropped. Refused while the chat has work to do.
    Hold {
        reply: Reply,
        release: oneshot::Receiver<()>,
    },
    /// End the agent, if there is one. Answered once that is saved.
    Finish {
        reply: Reply,
    },
    /// An event that needs nothing done before it.
    Event {
        event: Box<Event>,
        reply: Reply,
    },
}

/// A model, an effort level or a mode that the user chose.
struct NewOption {
    option: OptionKind,
    value: String,
    reply: Reply,
}

/// What the agent said to a new option.
struct OptionAnswer {
    new: NewOption,
    answer: Result<Value, String>,
}

pub struct ChatTask {
    services: Arc<Services>,
    id: String,
    state: ChatState,
    recorder: Recorder,
    /// Each prompt in the queue, by ID.
    prompts: HashMap<String, Prompt>,
    next_queue_position: i64,
    /// Set while the chat is awake.
    awake: Option<Awake>,
    /// Set while a prompt waits for a look at the session, which another program can have too.
    wants_look: bool,
    /// The session was looked at just now, for the prompt that goes out next.
    has_looked: bool,
    /// The prompts in the queue that are to be handed to the turn that runs.
    to_hand_over: VecDeque<String>,
    /// The number of the last process that started after a look at the session's history.
    looked_process: u32,
    checked_transcript: Option<(String, outside::Transcript)>,
    transcript_look: Option<TranscriptLook>,
    /// The agent's last line that the chat has taken in.
    last_line: Option<LinePlace>,
    news: mpsc::Sender<FromAgent>,
    from_agent: mpsc::Receiver<FromAgent>,
    option_answers: mpsc::Sender<OptionAnswer>,
    answered_options: mpsc::Receiver<OptionAnswer>,
}

struct TranscriptLook {
    segment_id: String,
    cursor: Option<String>,
    result: JoinHandle<(Result<outside::Found, ChatError>, outside::Transcript)>,
}

/// What a chat has only while its agent runs.
struct Awake {
    agent: Arc<dyn Agent>,
    /// The version of the agent that its adapter runs.
    engine_version: Option<String>,
    lines: Arc<LineLog>,
    start: ResumePoint,
    /// Where the agent may put files for the user to look at.
    artefacts: PathBuf,
    introducing: Introducing,
    /// The MCP servers that the agent lacks. They stay the same until the chat sleeps.
    servers: Vec<Value>,
    /// Every MCP server that it starts with.
    started: Vec<StartedServer>,
    /// Keeps the token good that the agent has for jdesk's own server.
    _pass: Option<CallerPass>,
    /// Whether a call to the server with jdesk's name is surely one to jdesk's own.
    is_own_server_known: bool,
    /// Set once the session is open. Dropping it closes the agent's input.
    connection: Option<Connection>,
    /// Set once the start is carried out.
    running: Option<RunningAgent>,
    scope: Option<ScopeWatch>,
    is_trace_whole: bool,
    quota_reply: QuotaReply,
    /// Options chosen before the session was open.
    options_to_send: Vec<NewOption>,
}

impl ChatTask {
    pub fn new(services: Arc<Services>, resume: ResumePoint) -> ChatTask {
        let (news, from_agent) = mpsc::channel(EVENT_ROOM);
        let (option_answers, answered_options) = mpsc::channel(EVENT_ROOM);
        let queue = resume.queue.iter().map(|prompt| prompt.id.clone());
        let held = resume.chat.queue_held_reason;
        let held = held.unwrap_or(HoldReason::AgentStopped);
        ChatTask {
            services,
            id: resume.chat.id.clone(),
            state: ChatState {
                standing_questions: resume.standing_questions.iter().cloned().collect(),
                ..ChatState::asleep(queue.collect(), held)
            },
            recorder: recorder(&resume),
            next_queue_position: resume.next_queue_position,
            prompts: resume
                .queue
                .into_iter()
                .map(|waiting| {
                    let prompt = Prompt {
                        id: waiting.id.clone(),
                        text: waiting.text,
                        attachments: waiting.attachments,
                    };
                    (waiting.id, prompt)
                })
                .collect(),
            awake: None,
            wants_look: false,
            has_looked: false,
            to_hand_over: VecDeque::new(),
            looked_process: 0,
            checked_transcript: None,
            transcript_look: None,
            last_line: None,
            news,
            from_agent,
            option_answers,
            answered_options,
        }
    }

    /// Runs until the helper stops. A chat keeps its task while it sleeps, so its process numbers never repeat.
    pub async fn run(mut self, mut requests: mpsc::Receiver<Request>) {
        loop {
            if self.wants_look {
                self.look_for_prompt().await;
                continue;
            }
            self.has_looked = false;
            if let Some(prompt_id) = self.to_hand_over.pop_front() {
                self.hand_to_turn(prompt_id).await;
                continue;
            }
            tokio::select! {
                Some(news) = self.from_agent.recv() => self.hear(news).await,
                Some(answered) = self.answered_options.recv() => self.option_answered(answered).await,
                request = requests.recv() => match request {
                    Some(request) => self.answer(request).await,
                    None => return,
                },
            }
        }
    }

    async fn hear(&mut self, news: FromAgent) {
        match news {
            FromAgent::Event(event) => self.step_or_log(event).await,
            FromAgent::Heard(event, at) => {
                self.note_quota(&event).await;
                self.note_introduction(&event).await;
                if names_tool_call(&event)
                    && let Some(scope) = self.awake.as_mut().and_then(|awake| awake.scope.as_mut())
                {
                    scope.note_tool_call();
                }
                self.last_line = event.line().cloned();
                let has_ended = matches!(event, Event::TurnEnded { .. });
                self.note_lost_sign_in(&event).await;
                let done = self.step_at(event, at).await;
                self.log_refusal(done);
                if let Some(awake) = self.awake.as_ref().filter(|_| has_ended) {
                    plan_check::after_turn(&self.services, awake.agent.kind());
                    self.look_after_turn().await;
                }
            }
            FromAgent::NewSegment {
                process,
                id,
                handover_text,
            } => {
                if process == self.state.process {
                    self.recorder.start_segment(id);
                    self.prepare_handover(handover_text).await;
                }
            }
            FromAgent::Opened {
                process,
                connection,
                is_new,
            } => {
                let is_newest = process == self.state.process;
                if let Some(awake) = self.awake.as_mut().filter(|_| is_newest) {
                    awake.scope = connection.process_id().and_then(ScopeWatch::of_process);
                    awake.connection = Some(connection);
                    if is_new {
                        awake.introducing.note_new_session();
                    }
                    for new in std::mem::take(&mut awake.options_to_send) {
                        self.set_option(new).await;
                    }
                }
            }
        }
    }

    /// Saves the plan's meters when the event ends a reply that has them.
    async fn note_quota(&mut self, event: &Event) {
        let Some(awake) = &mut self.awake else {
            return;
        };
        let Some(meters) = awake.quota_reply.hear(awake.agent.as_ref(), event) else {
            return;
        };
        let write = RecordWrite::Quota {
            segment_id: awake.start.segment.id.clone(),
            meters,
        };
        let now = clock::now_milliseconds();
        if let Err(error) = self.services.writer.record(vec![write], now).await {
            self.log_failure("save the figures of a plan", &error);
        }
    }

    /// Saves that the session has the introduction, once the agent has taken the prompt that it went with.
    async fn note_introduction(&mut self, event: &Event) {
        let Some(awake) = &mut self.awake else {
            return;
        };
        let Some(connection) = &awake.connection else {
            return;
        };
        if !awake.introducing.hear(event, connection.session_id()) {
            return;
        }
        let segment_id = awake.start.segment.id.clone();
        let fields = json!({ "introduction": hash_of(awake.introducing.text()) });
        if let Err(error) = self.write_row(Table::Segment, &segment_id, fields).await {
            self.log_failure("save that an agent was told about jdesk", &error);
        }
    }

    /// Keeps that the agent is not signed in any more, when a prompt failed for that.
    async fn note_lost_sign_in(&self, event: &Event) {
        let Event::TurnEnded { end, .. } = event else {
            return;
        };
        let is_lost = end.extra.get("error").is_some_and(asks_for_sign_in);
        let Some(awake) = self.awake.as_ref().filter(|_| is_lost) else {
            return;
        };
        let kind = awake.agent.kind();
        if let Err(error) = self.services.writer.save_sign_in(kind, false).await {
            self.log_failure("save that an agent is not signed in", &error);
        }
    }

    async fn answer(&mut self, request: Request) {
        // The caller may have gone. What it asked for stands either way.
        match request {
            Request::Tick => self.tick().await,
            Request::Sleep => self.sleep().await,
            Request::Prompt {
                prompt,
                into_turn,
                reply,
            } => {
                let done = self.prompt(prompt, into_turn).await;
                if done.is_err() && self.state.phase == Phase::Asleep {
                    // A new chat has its place before its first prompt comes.
                    self.services.places.give_back(&self.id);
                }
                let _ = reply.send(done);
            }
            Request::WakeAhead { reply } => {
                let done = self.wake_ahead().await;
                if done.is_err() && self.state.phase == Phase::Asleep {
                    // A prepared chat has its place before it is asked to wake.
                    self.services.places.give_back(&self.id);
                }
                let _ = reply.send(done);
            }
            Request::StartPrepared {
                project_id,
                handover,
                prompt,
                reply,
            } => {
                let started = self.start_prepared(project_id, handover, prompt).await;
                let _ = reply.send(started);
            }
            Request::ReleaseQueue { reply } => {
                let _ = reply.send(self.release_queue().await);
            }
            Request::StartAsChild { reply } => {
                let _ = reply.send(self.start_as_child().await);
            }
            Request::ChildNotStarted { reason, reply } => {
                let _ = reply.send(self.child_not_started(&reason).await);
            }
            Request::CancelAsChild { reply } => {
                let _ = reply.send(self.cancel_as_child().await);
            }
            Request::SetOption {
                option,
                value,
                reply,
            } => {
                let new = NewOption {
                    option,
                    value,
                    reply,
                };
                self.set_option(new).await;
            }
            Request::AnswerWithPrompt {
                question_id,
                answer,
                prompt,
                reply,
            } => {
                let done = self.answer_with_prompt(question_id, answer, prompt).await;
                let _ = reply.send(done);
            }
            Request::HandOver {
                to,
                preview_id,
                reply,
            } => {
                let _ = reply.send(self.hand_over(to, &preview_id).await);
            }
            Request::BringIn {
                is_forced,
                reason,
                reply,
            } => {
                let _ = reply.send(self.bring_in(is_forced, reason).await);
            }
            Request::NoteToldOptions { reply } => {
                let _ = reply.send(
                    self.note_told_options(Some(super::Reason::OutsideChats))
                        .await,
                );
            }
            Request::Fork { reply } => {
                let _ = reply.send(self.fork().await);
            }
            Request::Rebuild { reply } => {
                let _ = reply.send(self.rebuild().await);
            }
            Request::Hold { reply, release } => {
                let is_held = match self.check_has_no_work() {
                    Ok(()) => self.rest().await,
                    refused => refused,
                };
                if is_held.is_err() {
                    let _ = reply.send(is_held);
                } else if reply.send(is_held).is_ok() {
                    let _ = release.await;
                }
            }
            Request::Finish { reply } => {
                let process = self.state.process;
                let code = None;
                self.step_or_log(Event::AgentExited { process, code }).await;
                let _ = reply.send(Ok(()));
            }
            Request::Event { event, reply } => {
                let _ = reply.send(self.step(*event).await);
            }
        }
    }

    /// Puts a prompt in the queue. It wakes the chat, unless the queue is held.
    /// A prompt that the chat has already changes nothing.
    async fn prompt(&mut self, prompt: Prompt, into_turn: bool) -> Result<(), ChatError> {
        if let Some(chat_id) = self.services.chat_of_prompt(&prompt.id).await? {
            if chat_id == self.id {
                return Ok(());
            }
            return Err(ChatError::PromptIDTaken);
        }
        self.check_can_run().await?;
        if self.state.queue_held.is_none() {
            self.ready().await?;
        }
        let prompt_id = prompt.id.clone();
        // An agent knows a command only as the start of a prompt of its own.
        let into_turn = into_turn && !is_command(&prompt.text);
        self.save_prompt(self.next_queue_position, prompt).await?;
        self.next_queue_position += 1;
        self.step(Event::PromptSubmitted {
            prompt_id,
            into_turn,
        })
        .await
    }

    /// Nothing of it shows on the chat. A session that another program may go on with is left alone.
    async fn wake_ahead(&mut self) -> Result<(), ChatError> {
        if self.state.phase != Phase::Asleep {
            self.services.places.note_typing(&self.id);
            return Ok(());
        }
        let source = self.resume_point().await?.segment.source;
        if self.state.queue_held.is_some()
            || source != SegmentSource::Live
            || self.shared().await?.is_some()
        {
            return Ok(());
        }
        self.check_can_run().await?;
        self.wake().await?;
        self.services.places.note_ahead(&self.id);
        Ok(())
    }

    /// Makes a prepared chat one that the lists have, and sends its first prompt.
    async fn start_prepared(
        &mut self,
        project_id: Option<String>,
        handover: Option<String>,
        prompt: Prompt,
    ) -> Result<(), ChatError> {
        let Some(awake) = &self.awake else {
            return Err(ChatError::NotPrepared);
        };
        // Before anything is saved, because a chat that takes no prompt stays out of the lists.
        self.check_can_run().await?;
        let now = clock::now_milliseconds();
        let chat = json!({
            "origin": "jdesk",
            "project_id": project_id,
            "created_at": now,
            "last_activity_at": now,
        });
        let segment = json!({
            "started_at": now,
            "handover_pending": handover.is_some(),
            "handover_text": handover,
        });
        let rows = vec![
            patch(Table::Chat, &self.id, chat),
            patch(Table::Segment, &awake.start.segment.id, segment),
        ];
        self.services.writer.write(rows).await?;
        if let Some(text) = handover {
            self.step(Event::HandoverReady { text }).await?;
        }
        self.prompt(prompt, false).await
    }

    /// Makes the chat ready for a prompt that the user sends now: its session is free, the chat has all of it, and its agent
    /// is awake. A prompt that has to wait for a turn is looked at when it goes out.
    async fn ready(&mut self) -> Result<(), ChatError> {
        if self.state.is_working() {
            return self.wake().await;
        }
        self.ready_session().await?;
        self.has_looked = self.awake.is_some();
        self.wake().await
    }

    /// The prompt goes out before the ones that wait. It wakes the chat, also when the queue is held.
    async fn answer_with_prompt(
        &mut self,
        question_id: String,
        answer: Answer,
        prompt: Prompt,
    ) -> Result<(), ChatError> {
        if !self.state.standing_questions.contains(&question_id) {
            return Err(Refused::RequestNotOpen.into());
        }
        self.check_can_run().await?;
        self.ready().await?;
        self.save_prompt(BEFORE_QUEUE, prompt).await?;
        let row_id = question_id;
        self.step(Event::RequestAnswered { row_id, answer }).await
    }

    async fn save_prompt(&mut self, position: i64, prompt: Prompt) -> Result<(), ChatError> {
        let fields = json!({
            "chat_id": self.id,
            "position": position,
            "text": prompt.text,
            "attachments": prompt.attachments,
            "created_at": clock::now_milliseconds(),
        });
        self.write_row(Table::QueuedPrompt, &prompt.id, fields)
            .await?;
        self.prompts.insert(prompt.id.clone(), prompt);
        Ok(())
    }

    /// Puts the old agent to sleep and makes a segment for the new one, which starts with the next prompt.
    async fn hand_over(&mut self, to: NewAgent, preview_id: &str) -> Result<(), ChatError> {
        self.check_has_no_work()?;
        if self.resume_point().await?.segment.messages_only {
            // The new agent's part goes after it, and nothing would bring in the rest later.
            self.bring_in(true, None).await?;
        }
        let chat = self.resume_point().await?;
        self.services.check_can_take_over(&chat, &to).await?;
        let preview = handover::preview(&self.services, &chat, to.agent).await?;
        if preview.preview_id != preview_id {
            return Err(ChatError::PreviewChanged);
        }
        let mode = self
            .services
            .agent(to.agent)
            .await?
            .ask_first_mode()
            .to_string();
        self.rest().await?;

        let now = clock::now_milliseconds();
        let old_segment = json!({
            "ended_at": now,
            "handover_pending": false,
            "handover_text": null,
        });
        let has_text = !preview.text.is_empty();
        let new_segment = json!({
            "chat_id": self.id,
            "position": chat.segment.position + 1,
            "agent": to.agent,
            "source": "live",
            "started_at": now,
            "handover_pending": has_text,
            "handover_text": has_text.then_some(preview.text),
        });
        // Each agent has models, effort levels and modes of its own.
        let options = json!({
            "mode": mode,
            "model": to.model,
            "effort": null,
            "last_error": null,
        });
        let rows = vec![
            patch(Table::Segment, &chat.segment.id, old_segment),
            patch(Table::Segment, &random::uuid()?, new_segment),
            patch(Table::Chat, &self.id, options),
        ];
        self.services.writer.write(rows).await?;
        Ok(())
    }

    async fn release_queue(&mut self) -> Result<(), ChatError> {
        self.check_can_run().await?;
        if !self.state.queue.is_empty() {
            self.ready().await?;
        }
        self.step(Event::QueueReleased).await
    }

    async fn start_as_child(&mut self) -> Result<(), ChatError> {
        let done = match self.state.queue_held {
            Some(HoldReason::NoPlace) => self.release_queue().await,
            _ => Ok(()),
        };
        if self.state.phase == Phase::Asleep {
            self.services.places.give_back(&self.id);
        }
        done
    }

    async fn child_not_started(&mut self, reason: &str) -> Result<(), ChatError> {
        self.step(Event::QueueHeld(HoldReason::StartFailed)).await?;
        let fields = json!({ "last_error": reason });
        self.write_row(Table::Chat, &self.id, fields).await?;
        self.services.chat_moved.notify_waiters();
        Ok(())
    }

    /// A subagent that is done already stays as it is.
    async fn cancel_as_child(&mut self) -> Result<(), ChatError> {
        if self.state.phase == Phase::Running
            && let Some(turn) = &self.state.turn
        {
            let target = CancelTarget::Turn(turn.id.clone());
            return self.step(Event::CancelAsked(target)).await;
        }
        self.step(Event::QueueHeld(HoldReason::Cancelled)).await
    }

    /// Fails for a chat that takes no prompt, and when the folder would make the agent run something that has not been
    /// allowed. A chat that is awake is checked too, because an agent may take up a new hook while it runs.
    async fn check_can_run(&self) -> Result<(), ChatError> {
        let ResumePoint { chat, segment, .. } = self.resume_point().await?;
        if chat.archived_at.is_some() {
            return Err(ChatError::Archived);
        }
        let agent = self.services.agent(segment.agent).await?;
        let folder = Path::new(&chat.folder);
        if !self.services.trust.allows(agent, folder).await? {
            return Err(ChatError::FolderNotTrusted);
        }
        Ok(())
    }

    /// Fails for a chat that works or waits for an answer.
    fn check_has_no_work(&self) -> Result<(), ChatError> {
        if self.state.is_working() || !self.state.standing_questions.is_empty() {
            return Err(ChatError::Working);
        }
        Ok(())
    }

    /// Puts an idle chat to sleep. Fails when the chat has work to do.
    async fn rest(&mut self) -> Result<(), ChatError> {
        if self.state.phase != Phase::Asleep {
            self.sleep().await;
        }
        if self.state.phase != Phase::Asleep {
            return Err(ChatError::Working);
        }
        Ok(())
    }

    // A session that other programs can have too

    /// The chat with the session from outside that it is in. `None` once it has left that, and for a chat of jdesk's own.
    async fn shared(&self) -> Result<Option<(ResumePoint, OutsideSession)>, ChatError> {
        let id = self.id.clone();
        let read = move |reader: &mut jdesk_store::Reader| {
            Ok((reader.resume_point(&id)?, reader.session_of_chat(&id)?))
        };
        let (chat, session) = self.services.readers.read(read).await?;
        let chat = chat.ok_or(ChatError::UnknownChat)?;
        Ok(session
            .filter(|session| is_in(&chat.segment, session))
            .map(|session| (chat, session)))
    }

    async fn bring_in(
        &mut self,
        is_forced: bool,
        reason: Option<super::Reason>,
    ) -> Result<(), ChatError> {
        if self.state.is_working() {
            return Ok(());
        }
        let Some((chat, session)) = self.shared().await? else {
            return Ok(());
        };
        if chat.segment.source != SegmentSource::Live {
            return self.bring_in_read(&chat, &session, is_forced, reason).await;
        }
        let (found, mark) = self.live_news(&chat, &session, is_forced, reason).await?;
        let is_behind = found.has_messages() || found.is_other_history();
        // With a command of a turn left running, the news waits.
        if is_behind && self.rest().await.is_err() {
            return Ok(());
        }
        self.save_live_news(&chat, &session, found, mark).await
    }

    async fn bring_in_read(
        &self,
        chat: &ResumePoint,
        session: &OutsideSession,
        is_forced: bool,
        reason: Option<super::Reason>,
    ) -> Result<(), ChatError> {
        let read = outside::bring_in(&self.services, chat, session, is_forced, reason).await;
        if !read.as_ref().is_err_and(ChatError::is_read_already) {
            return read;
        }
        // The background has read the messages again in the meantime.
        match self.shared().await? {
            Some((chat, session)) => {
                outside::bring_in(&self.services, &chat, &session, is_forced, reason).await
            }
            None => Ok(()),
        }
    }

    /// Makes sure that no other program has the session, that the chat has all of it, and that an agent that is awake
    /// knows all of it. An agent that does not is put to sleep, because it would go on from an old place and the turns
    /// after that place would be lost.
    async fn ready_session(&mut self) -> Result<(), ChatError> {
        let Some((chat, session)) = self.shared().await? else {
            return Ok(());
        };
        let keeps_others_out =
            self.services.agent(session.agent).await?.open_check() == OpenCheck::Resume;
        if keeps_others_out && self.awake.is_some() {
            return Ok(());
        }
        // The look at such a session ends the agent that reads it, so it comes last.
        if !keeps_others_out {
            outside::check_not_open(&self.services, &session).await?;
        }
        match self.catch_up_for_prompt(&chat, &session).await {
            // The chat goes on in a new session then.
            Err(ChatError::SessionGone) if self.services.outside.can_read(session.agent) => {}
            caught_up => caught_up?,
        }
        if keeps_others_out {
            outside::check_not_open(&self.services, &session).await?;
        }
        let chat = self.resume_point().await?;
        if chat.segment.source != SegmentSource::Live {
            if let Err(error) = self.note_told_options(None).await {
                // The session goes on with what its agent chooses then.
                let log = &self.services.log;
                log.trouble(
                    &format!("chat {} has no model from its session", self.id),
                    &error,
                );
            }
            outside::go_on(&self.services, &chat, &session).await?;
        }
        Ok(())
    }

    async fn catch_up_for_prompt(
        &mut self,
        chat: &ResumePoint,
        session: &OutsideSession,
    ) -> Result<(), ChatError> {
        if chat.segment.source != SegmentSource::Live {
            return self.bring_in_read(chat, session, false, None).await;
        }
        let (found, mark) = self.live_news(chat, session, false, None).await?;
        // An agent that has just started knows the history as it is now.
        let has_just_started = self.looked_process != self.state.process;
        let is_behind = found.has_messages() || found.is_other_history() && !has_just_started;
        if is_behind {
            self.rest().await?;
        }
        self.save_live_news(chat, session, found, mark).await?;
        self.looked_process = self.state.process;
        Ok(())
    }

    /// A turn can finish before its own writes finish. A fresh mark needs another history read.
    async fn look_after_turn(&mut self) {
        if self.checked_transcript.is_none() || self.wants_look {
            return;
        }
        let Ok(Some((chat, session))) = self.shared().await else {
            return;
        };
        if chat.segment.source != SegmentSource::Live
            || !self.services.outside.can_read(session.agent)
        {
            return;
        }
        let Some(mark) = outside::Transcript::of(&self.services, &session).await else {
            return;
        };
        if self.has_checked(&chat, Some(&mark)) {
            return;
        }
        let segment_id = chat.segment.id.clone();
        let cursor = chat.segment.read_cursor.clone();
        let services = Arc::clone(&self.services);
        let result = tokio::spawn(async move {
            let found = outside::find_news(
                &services,
                &chat,
                &session,
                Some(super::Reason::OutsideChats),
            )
            .await;
            (found, mark)
        });
        self.transcript_look = Some(TranscriptLook {
            segment_id,
            cursor,
            result,
        });
    }

    fn has_checked(&self, chat: &ResumePoint, current: Option<&outside::Transcript>) -> bool {
        self.checked_transcript
            .as_ref()
            .is_some_and(|(segment_id, mark)| {
                *segment_id == chat.segment.id && Some(mark) == current
            })
    }

    async fn live_news(
        &mut self,
        chat: &ResumePoint,
        session: &OutsideSession,
        is_forced: bool,
        reason: Option<super::Reason>,
    ) -> Result<(outside::Found, Option<outside::Transcript>), ChatError> {
        let mut current = outside::Transcript::of(&self.services, session).await;
        if !is_forced && self.has_checked(chat, current.as_ref()) {
            return Ok((outside::Found::default(), current));
        }
        self.checked_transcript = None;
        if let Some(look) = self.transcript_look.take().filter(|look| {
            !is_forced
                && look.segment_id == chat.segment.id
                && look.cursor == chat.segment.read_cursor
        }) && let Ok((Ok(found), before)) = look.result.await
        {
            current = outside::Transcript::of(&self.services, session).await;
            if current.as_ref() == Some(&before) {
                return Ok((found, current));
            }
        }
        let found = outside::find_news(&self.services, chat, session, reason).await?;
        if current.is_some()
            && !found.has_messages()
            && current != outside::Transcript::of(&self.services, session).await
        {
            current = None;
        }
        Ok((found, current))
    }

    async fn save_live_news(
        &mut self,
        chat: &ResumePoint,
        session: &OutsideSession,
        found: outside::Found,
        mark: Option<outside::Transcript>,
    ) -> Result<(), ChatError> {
        let confirms_history = found.confirms_history();
        found.save(&self.services, chat, session).await?;
        if confirms_history {
            self.checked_transcript = mark.map(|mark| (chat.segment.id.clone(), mark));
        }
        Ok(())
    }

    /// Answers `Effect::CheckSession`. An agent that is behind is started again, and asks for another look once it is ready.
    async fn look_for_prompt(&mut self) {
        self.wants_look = false;
        let process = self.state.process;
        let was_held = self.state.queue_held.is_some();
        let is_clear = match std::mem::take(&mut self.has_looked) {
            true => Ok(()),
            false => self.ready_session().await,
        };
        if let Err(error) = is_clear {
            if !matches!(error, ChatError::OpenElsewhere) {
                let log = &self.services.log;
                log.trouble(&format!("chat {} holds its prompts", self.id), &error);
            }
            self.step_or_log(Event::SessionTaken { process }).await;
            return;
        }
        if self.state.phase != Phase::Asleep {
            self.step_or_log(Event::SessionClear { process }).await;
            return;
        }
        if let Err(error) = self.wake().await {
            let log = &self.services.log;
            log.trouble(&format!("chat {} holds its prompts", self.id), &error);
            return;
        }
        if !was_held {
            self.step_or_log(Event::QueueReleased).await;
        }
    }

    async fn note_told_options(&self, reason: Option<super::Reason>) -> Result<(), ChatError> {
        if self.state.is_working() {
            return Ok(());
        }
        match self.shared().await? {
            Some((chat, session)) => {
                outside::note_told_options(&self.services, &chat.chat, &session, reason).await
            }
            None => Ok(()),
        }
    }

    async fn fork(&mut self) -> Result<(), ChatError> {
        self.check_can_run().await?;
        let (chat, session) = self.shared().await?.ok_or(ChatError::Own)?;
        let folder = Path::new(&chat.chat.folder);
        if !folder.is_dir() {
            return Err(ChatError::FolderMissing(folder.to_path_buf()));
        }
        self.rest().await?;
        // The copy has everything up to now, so the chat has to have it too.
        if chat.segment.source != SegmentSource::Load {
            self.bring_in(false, None).await?;
        }
        let chat = self.resume_point().await?;
        outside::fork(&self.services, &chat, &session).await
    }

    /// The chat hears nothing else meanwhile, so it stays asleep.
    async fn rebuild(&mut self) -> Result<(), ChatError> {
        self.rest().await?;
        let data = self.services.data.clone();
        let contents = Arc::clone(&self.services.contents);
        let id = self.id.clone();
        let rebuilt = tokio::task::spawn_blocking(move || rebuild::prepare(&data, &contents, &id))
            .await
            .map_err(HelperError::Task)??;
        self.services.writer.replace_chat(rebuilt).await?;
        Ok(())
    }

    // Options

    /// Sends the option to the agent, whose answer comes to `option_answered`. With no agent it is only saved.
    async fn set_option(&mut self, new: NewOption) {
        let Some(awake) = &mut self.awake else {
            let saved = self.save_offered_option(new.option, &new.value).await;
            let _ = new.reply.send(saved);
            return;
        };
        let Some(connection) = &awake.connection else {
            awake.options_to_send.push(new);
            return;
        };
        if new.option == OptionKind::Mode && !awake.agent.offers_mode(&new.value) {
            let NewOption {
                option,
                value,
                reply,
            } = new;
            let _ = reply.send(Err(ChatError::NotOffered { option, value }));
            return;
        }
        let sent = match new.option {
            OptionKind::Mode => connection
                .send_mode(awake.agent.mode_setting(&new.value))
                .map(|answer| Some(answer.boxed())),
            OptionKind::Model | OptionKind::Effort => connection
                .send_option(new.option, &new.value)
                .map(|answer| answer.map(FutureExt::boxed)),
        };
        let answer = match sent {
            Ok(Some(answer)) => answer,
            Ok(None) => {
                let NewOption {
                    option,
                    value,
                    reply,
                } = new;
                let _ = reply.send(Err(ChatError::NotOffered { option, value }));
                return;
            }
            Err(error) => {
                let refused = ChatError::OptionRefused {
                    option: new.option,
                    reason: error.message,
                };
                let _ = new.reply.send(Err(refused));
                return;
            }
        };
        let answers = self.option_answers.clone();
        tokio::spawn(async move {
            let answer = match tokio::time::timeout(OPTION_LIMIT, answer).await {
                Ok(answer) => answer.map_err(|error| error.message),
                Err(_) => Err("it did not answer".to_string()),
            };
            // The chat is gone only when the helper stops.
            let _ = answers.send(OptionAnswer { new, answer }).await;
        });
    }

    async fn option_answered(&mut self, OptionAnswer { new, answer }: OptionAnswer) {
        let done = match answer {
            Ok(answer) => {
                if let Some(connection) = self
                    .awake
                    .as_mut()
                    .and_then(|awake| awake.connection.as_mut())
                {
                    connection.note_options(&answer);
                }
                self.save_option(new.option, &new.value).await
            }
            Err(reason) => Err(ChatError::OptionRefused {
                option: new.option,
                reason,
            }),
        };
        let _ = new.reply.send(done);
    }

    /// Saves an option for the next start, if the chat's last session offered it.
    /// Nothing is known of a chat whose agent has never started.
    async fn save_offered_option(&self, option: OptionKind, value: &str) -> Result<(), ChatError> {
        let offered = self.resume_point().await?.segment.options;
        let is_offered = offered.is_none_or(|offered| {
            offered
                .choices(option)
                .iter()
                .any(|choice| choice.value == value)
        });
        if !is_offered {
            let value = value.to_string();
            return Err(ChatError::NotOffered { option, value });
        }
        self.save_option(option, value).await
    }

    async fn save_option(&self, option: OptionKind, value: &str) -> Result<(), ChatError> {
        let fields = Map::from_iter([(option.name().to_string(), json!(value))]);
        self.write_row(Table::Chat, &self.id, Value::Object(fields))
            .await?;
        Ok(())
    }

    async fn resume_point(&self) -> Result<ResumePoint, ChatError> {
        let id = self.id.clone();
        self.services
            .readers
            .read(move |reader| reader.resume_point(&id))
            .await?
            .ok_or(ChatError::UnknownChat)
    }

    // Waking and sleeping

    async fn sleep(&mut self) {
        // A tick tells of a command left running only after two looks at the scope, and a sleep would end it.
        let watch = self.awake.as_mut().and_then(|awake| awake.scope.as_mut());
        if watch.is_some_and(ScopeWatch::is_busy_now) {
            let process = self.state.process;
            let busy = true;
            self.step_or_log(Event::ScopeBusyChanged { process, busy })
                .await;
        }
        if self.step(Event::SleepAsked).await.is_err() {
            let is_working = self.state.is_working();
            self.services.places.refuses_to_sleep(&self.id, is_working);
        }
    }

    /// Starts the chat's agent, if the chat is asleep. Returns before the agent is ready.
    async fn wake(&mut self) -> Result<(), ChatError> {
        if self.state.phase != Phase::Asleep {
            return Ok(());
        }
        self.services.places.take(&self.id).await?;
        let options = match self.open_segment().await {
            Ok(options) => options,
            Err(error) => {
                self.services.places.give_back(&self.id);
                return Err(error);
            }
        };
        self.step(Event::StartAsked(options)).await?;
        let segment = self.awake.as_ref().map(|awake| &awake.start.segment);
        if let Some(segment) = segment.filter(|segment| segment.handover_pending) {
            let text = segment.handover_text.clone();
            self.prepare_handover(text).await;
        }
        Ok(())
    }

    /// Has a text sent before the next prompt, because the session is new. With none given, it is what was said last.
    async fn prepare_handover(&mut self, text: Option<String>) {
        if let Some(text) = text {
            self.step_or_log(Event::HandoverReady { text }).await;
            return;
        }
        let id = self.id.clone();
        let past = self
            .services
            .readers
            .read(move |reader| reader.past(&id, LONGEST_HANDOVER))
            .await;
        match past {
            Ok(past) => {
                if let Some(text) = handover_text(Reason::SessionGone, &past) {
                    self.step_or_log(Event::HandoverReady { text }).await;
                }
            }
            Err(error) => self.log_failure("read what was said before", &error),
        }
    }

    /// Gets what the agent's lines need ready, and gives what to start the agent with.
    async fn open_segment(&mut self) -> Result<StartOptions, ChatError> {
        let resume = self.resume_point().await?;
        let agent = self.services.agent(resume.segment.agent).await?;
        if !Path::new(&resume.chat.folder).is_dir() {
            let folder = resume.chat.folder.clone().into();
            return Err(ChatError::FolderMissing(folder));
        }

        let segment_id = resume.segment.id.clone();
        let readers = &self.services.readers;
        let line_after_rows = readers
            .read(move |reader| reader.line_after_rows(&segment_id))
            .await?;
        let trace = Trace::open(
            &TraceFiles::new(&self.services.data, &self.id, &resume.segment.id),
            &agent.command().program,
            resume.segment.next_line,
            line_after_rows,
        )
        .map_err(HelperError::Store)?;
        let artefacts = self
            .services
            .data
            .open_chat_artefacts(&self.id)
            .map_err(HelperError::Store)?;
        let folder = Path::new(&resume.chat.folder);
        let installed = self.services.installed_agents().await;
        let HandedServers {
            mut servers,
            started,
            mut secrets,
            is_every_config_read,
        } = self
            .services
            .servers
            .hand_to(&agent, installed, folder)
            .await?;
        let mut pass = None;
        if resume.chat.parent_chat_id.is_none() && self.may_start_subagents().await? {
            let (token, own_pass) = self.services.callers.admit(&self.id)?;
            servers.push(json!({
                "type": "http",
                "name": SERVER_NAME,
                "url": self.services.own_server,
                "headers": [{ "name": "Authorization", "value": format!("Bearer {token}") }],
            }));
            secrets = secrets.with(&token);
            pass = Some(own_pass);
        }
        let fields = json!({ "servers": &started });
        self.write_row(Table::Segment, &resume.segment.id, fields)
            .await?;
        let installed = self.services.installed(agent.kind()).await;
        let engine_version = installed.and_then(|installed| installed.version);
        let mut options = start_options(&resume.chat, agent.as_ref());
        options.is_shared = self.shared().await?.is_some();
        self.recorder = recorder(&resume);
        let known = resume.segment.introduction.as_deref();
        let introducing = Introducing::new(introduction(&artefacts), known);
        self.awake = Some(Awake {
            agent,
            engine_version: engine_version.map(|version| version.to_string()),
            lines: Arc::new(LineLog::new(resume.segment.id.clone(), trace, secrets)),
            is_trace_whole: resume.chat.trace_whole,
            quota_reply: QuotaReply::default(),
            start: resume,
            artefacts,
            introducing,
            servers,
            is_own_server_known: pass.is_some() && is_every_config_read && !has_own_name(&started),
            started,
            _pass: pass,
            connection: None,
            running: None,
            scope: None,
            options_to_send: Vec::new(),
        });
        Ok(options)
    }

    /// Whether the user lets a chat start subagents in other agents.
    async fn may_start_subagents(&self) -> Result<bool, HelperError> {
        let settings = self.services.readers.read(|reader| reader.settings());
        Ok(settings.await?.allows_subagents_in_other_agents())
    }

    /// Starts nothing when the helper stops. The chat is then told to finish.
    fn start_agent(&mut self, process: u32, options: StartOptions) {
        if self.services.places.is_closed() {
            return;
        }
        let Some(awake) = &mut self.awake else {
            return;
        };
        let services = &self.services;
        let mut environment = services.environment().for_agent(&services.session_file);
        environment.insert(
            ARTEFACTS_VARIABLE.to_string(),
            awake.artefacts.display().to_string(),
        );
        awake.running = acp::start(acp::Start {
            agent: Arc::clone(&awake.agent),
            process,
            environment,
            folder: awake.start.chat.folder.clone().into(),
            artefacts: awake.artefacts.clone(),
            introduction: awake.introducing.text().to_string(),
            introduction_hash: hash_of(awake.introducing.text()),
            servers: awake.servers.clone(),
            started: awake.started.clone(),
            home: services.environment().home(),
            scope: services.scopes.name(&self.id, process),
            options,
            is_child: awake.start.chat.parent_chat_id.is_some(),
            segment: awake.start.segment.clone(),
            engine_version: awake.engine_version.clone(),
            lines: Arc::clone(&awake.lines),
            data: services.data.clone(),
            writer: services.writer.clone(),
            news: self.news.clone(),
        });
    }

    /// Waits for the last lines of the agent, keeps the number of the segment's next line, and compresses the trace.
    async fn put_away(&mut self) {
        if let Some(awake) = &mut self.awake
            && let Some(running) = awake.running.take()
            && !running.hear_out(&mut self.from_agent).await
        {
            awake.lines.note_gap();
        }
        self.note_gap_in_trace().await;
        let Some(awake) = self.awake.take() else {
            return;
        };
        for new in awake.options_to_send {
            let saved = self.save_offered_option(new.option, &new.value).await;
            let _ = new.reply.send(saved);
        }
        let Some((segment_id, next_line)) = awake.lines.close() else {
            return;
        };
        let fields = json!({ "next_line": next_line });
        if let Err(error) = self.write_row(Table::Segment, &segment_id, fields).await {
            // The next start finds the number in the trace, so the trace stays as it is.
            self.log_failure("keep the place in a trace", &error);
            return;
        }
        let files = TraceFiles::new(&self.services.data, &self.id, &segment_id);
        match tokio::task::spawn_blocking(move || files.compress()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => self.log_failure("compress a trace", &error.into()),
            Err(error) => self.log_failure("compress a trace", &HelperError::Task(error)),
        }
    }

    /// Marks on the chat's row that its trace has a gap, once.
    async fn note_gap_in_trace(&mut self) {
        let Some(awake) = &mut self.awake else {
            return;
        };
        if !awake.is_trace_whole || awake.lines.is_whole() {
            return;
        }
        awake.is_trace_whole = false;
        if let Err(error) = self
            .services
            .writer
            .write(vec![mark_trace_lost(&self.id)])
            .await
        {
            self.log_failure("mark a trace that has a gap", &error);
        }
    }

    // Steps

    async fn tick(&mut self) {
        if self.state.phase == Phase::Asleep {
            return;
        }
        self.note_gap_in_trace().await;
        if let Some(busy) = self.look_at_scope() {
            let process = self.state.process;
            self.step_or_log(Event::ScopeBusyChanged { process, busy })
                .await;
        }
        self.step_or_log(Event::Tick).await;
    }

    /// Whether the scope is busy, when that is news. Only a scope with no turn open can tell.
    fn look_at_scope(&mut self) -> Option<bool> {
        let watch = self.awake.as_mut()?.scope.as_mut()?;
        if self.state.turn.is_some() {
            watch.note_turn();
            return None;
        }
        watch.look()
    }

    /// For an event that nobody waits on the answer to. A refusal of one is a fault in the helper.
    async fn step_or_log(&mut self, event: Event) {
        let done = self.step(event).await;
        self.log_refusal(done);
    }

    fn log_refusal(&self, done: Result<(), ChatError>) {
        if let Err(error) = done {
            let log = &self.services.log;
            log.failure(&format!("chat {} refused an event", self.id), &error);
        }
    }

    async fn step(&mut self, event: Event) -> Result<(), ChatError> {
        self.step_at(event, clock::now()).await
    }

    async fn step_at(&mut self, event: Event, at: Clocks) -> Result<(), ChatError> {
        let limits = self.limits();
        // The trace has the line of an event that a line made.
        let own_event = event.line().is_none().then(|| {
            OwnEvent::new(
                event.clone(),
                &self.state,
                self.last_line.clone(),
                limits.clone(),
            )
        });
        let is_tick = event == Event::Tick;
        let step = step(&self.state, event, at, &limits)?;
        let is_news = !is_tick || changes_more_than_the_time(&self.state, &step.state);
        let has_moved = turn_id(&self.state) != turn_id(&step.state);
        self.state = step.state;
        if let (Some(event), Some(awake)) = (own_event, &self.awake)
            && is_news
        {
            awake.lines.note_event(&event, at);
        }

        let mut effects = step.effects.into_iter();
        while let Some(effect) = effects.next() {
            if let Err(error) = self.carry_out(effect).await {
                self.log_failure("save what a chat did", &error);
                self.end_agent(effects).await;
                self.give_up().await;
                break;
            }
        }
        if self.state.phase == Phase::Asleep && self.awake.is_some() {
            self.put_away().await;
        }
        if has_moved {
            self.services.chat_moved.notify_waiters();
        }
        Ok(())
    }

    fn limits(&self) -> Limits {
        let agent = self.awake.as_ref().map(|awake| &awake.agent);
        Limits {
            stall: self.services.stall,
            long_running: LONG_RUNNING,
            agent_marks_late_turn_end: agent.is_some_and(|agent| agent.marks_late_turn_end()),
            takes_messages: self.connection().is_some_and(Connection::takes_messages),
            keeps_messages_for_requests: agent
                .is_some_and(|agent| agent.keeps_messages_for_requests()),
            allows_own_wait: self
                .awake
                .as_ref()
                .is_some_and(|awake| awake.is_own_server_known),
        }
    }

    /// Carries out those of a step's effects that end the agent and give the chat's place back.
    /// After a write that failed, the others would act on what is not saved.
    async fn end_agent(&mut self, effects: impl Iterator<Item = Effect>) {
        for effect in effects {
            let is_part_of_end = matches!(
                effect,
                Effect::CloseInput | Effect::EndScope { .. } | Effect::Report(_)
            );
            if is_part_of_end {
                // The rows that can't be written now are put right when the helper next starts.
                let _ = self.carry_out(effect).await;
            }
        }
    }

    /// Stops the agent of a chat whose rows can't be written, because what it does would be lost.
    async fn give_up(&mut self) {
        let process = self.state.process;
        let exited = Event::AgentExited {
            process,
            code: None,
        };
        let Ok(step) = step(&self.state, exited, clock::now(), &self.limits()) else {
            return;
        };
        self.state = step.state;
        for effect in step.effects {
            // The rows that can't be written now are put right when the helper next starts.
            let _ = self.carry_out(effect).await;
        }
    }

    async fn carry_out(&mut self, effect: Effect) -> Result<(), HelperError> {
        match effect {
            Effect::StartAgent { process, options } => self.start_agent(process, options),
            Effect::CheckSession => self.wants_look = true,
            Effect::CloseSession => {
                if let Some(connection) = self.connection() {
                    connection.close_session().await;
                }
            }
            Effect::CloseInput => self.close_input(),
            Effect::EndScope { process } => {
                self.close_input();
                self.end_scope(process).await;
            }
            Effect::SendPrompt { turn_id, handover } => {
                self.send_prompt(&turn_id, handover).await?;
            }
            Effect::SendIntoTurn { prompt_id } => self.to_hand_over.push_back(prompt_id),
            Effect::SendCancel => {
                if let Some(Err(error)) = self.connection().map(Connection::send_cancel) {
                    self.log_refused_send(&error);
                }
            }
            Effect::SendAnswer {
                kind,
                request_id,
                answer,
            } => {
                if let Some(connection) = self.connection() {
                    connection.send_answer(kind, &request_id, &answer);
                }
            }
            Effect::Write(write) => {
                let writes = self.recorder.record(&write);
                if !writes.is_empty() {
                    self.services.writer.record(writes, write.at).await?;
                }
                self.note_messages(&write.changes).await?;
            }
            Effect::Alert(alert) => self.services.windows.tell(&self.id, alert),
            Effect::Report(report) => self.report(report).await?,
        }
        Ok(())
    }

    /// Ends the agent of this process number with everything it started, also when systemd has not made its scope yet.
    async fn end_scope(&mut self, process: u32) {
        let scope = self.services.scopes.name(&self.id, process);
        let mut ended = scope::end(&scope).await;
        if let Some(agent) = self.awake.as_mut().and_then(|awake| awake.running.as_mut()) {
            // The process joins its scope first and then becomes the agent, so it can start nothing outside one.
            if agent.end().await {
                let log = &self.services.log;
                log.warn(&format!(
                    "the agent of chat {} did not end by itself and was killed with SIGKILL, in {scope}",
                    self.id
                ));
            }
            if !matches!(ended, Ok(true)) {
                ended = scope::end(&scope).await;
            }
        }
        if let Err(error) = ended {
            self.log_failure("end a chat's scope", &error);
        }
    }

    async fn send_prompt(
        &mut self,
        turn_id: &str,
        handover: Option<String>,
    ) -> Result<(), HelperError> {
        let Some(prompt) = self.prompts.remove(turn_id) else {
            return Ok(());
        };
        let mut content = prompt.content(&self.services.contents).await?;
        if let Some(text) = handover {
            content.insert(0, json!({ "type": "text", "text": text }));
        }
        let Some(awake) = &mut self.awake else {
            return Ok(());
        };
        if let Some(scope) = &mut awake.scope {
            scope.note_turn();
        }
        if let Some(text) = awake.introducing.block_for(&prompt.text) {
            content.insert(0, json!({ "type": "text", "text": text }));
        }
        awake
            .quota_reply
            .note_prompt(awake.agent.as_ref(), &prompt.text);
        if let Some(Err(error)) = self.connection().map(|open| open.send_prompt(content)) {
            self.log_refused_send(&error);
        }
        Ok(())
    }

    /// Hands a waiting prompt to the turn that runs. It stays in the queue until the agent has taken it.
    async fn hand_to_turn(&mut self, prompt_id: String) {
        // The turn may have ended with its agent since.
        if !self.state.going_in.contains_key(&prompt_id) {
            return;
        }
        if let Err(error) = self.send_into_turn(&prompt_id).await {
            let log = &self.services.log;
            log.trouble(
                &format!("a message for the turn of chat {} waits", self.id),
                &error,
            );
            self.step_or_log(Event::MessageNotSent { prompt_id }).await;
        }
    }

    async fn send_into_turn(&mut self, prompt_id: &str) -> Result<(), ChatError> {
        self.check_turn_may_go_on().await?;
        let Some(prompt) = self.prompts.get(prompt_id) else {
            return Err(Refused::PromptNotQueued.into());
        };
        let mut content = prompt.content(&self.services.contents).await?;
        let Some(awake) = &mut self.awake else {
            return Err(Refused::PromptNotQueued.into());
        };
        let Some(connection) = &awake.connection else {
            return Err(Refused::PromptNotQueued.into());
        };
        if let Some(text) = awake.introducing.block_for_turn() {
            content.insert(0, json!({ "type": "text", "text": text }));
        }
        connection
            .send_into_turn(awake.agent.as_ref(), prompt_id, content)
            .map_err(|error| AgentError::Refused {
                what: "a message".to_string(),
                reason: error.message,
            })?;
        Ok(())
    }

    /// Fails when another program has the session open too, because a message would then go into one of two turns.
    async fn check_turn_may_go_on(&self) -> Result<(), ChatError> {
        if !self.state.is_shared {
            return Ok(());
        }
        let Some((_, session)) = self.shared().await? else {
            return Ok(());
        };
        let agent = self.services.agent(session.agent).await?;
        if agent.open_check() == OpenCheck::Resume {
            // The agent that runs keeps the others out.
            return Ok(());
        }
        outside::check_not_open(&self.services, &session).await
    }

    /// Forgets the prompts that went into the turn, and keeps whether the introduction went with one.
    async fn note_messages(&mut self, changes: &[Change]) -> Result<(), HelperError> {
        for change in changes {
            let was_taken = match change {
                Change::PromptWentIn { prompt_id } => {
                    self.prompts.remove(prompt_id);
                    true
                }
                Change::PromptGoesIn { goes_in: false, .. } => false,
                _ => continue,
            };
            let Some(awake) = &mut self.awake else {
                continue;
            };
            if awake.introducing.note_message(was_taken) {
                let segment_id = awake.start.segment.id.clone();
                let fields = json!({ "introduction": hash_of(awake.introducing.text()) });
                self.write_row(Table::Segment, &segment_id, fields).await?;
            }
        }
        Ok(())
    }

    async fn report(&self, report: Report) -> Result<(), HelperError> {
        let fields = json!({
            "state": report.status,
            "queue_held": report.queue_held.is_some(),
            "queue_held_reason": report.queue_held,
        });
        let written = self.write_row(Table::Chat, &self.id, fields).await;
        // The place is counted right even when the row is not.
        let is_asleep = report.is_asleep;
        self.services.places.report(&self.id, report);
        self.services.chat_moved.notify_waiters();
        if is_asleep {
            summaries::after_sleep(&self.services, &self.id);
        }
        written
    }

    fn connection(&self) -> Option<&Connection> {
        self.awake.as_ref()?.connection.as_ref()
    }

    fn close_input(&mut self) {
        if let Some(awake) = &mut self.awake {
            awake.connection = None;
        }
    }

    async fn write_row(&self, table: Table, id: &str, fields: Value) -> Result<(), HelperError> {
        let Value::Object(fields) = fields else {
            return Ok(());
        };
        let id = id.to_string();
        self.services
            .writer
            .write(vec![Patch { table, id, fields }])
            .await?;
        Ok(())
    }

    fn log_failure(&self, action: &str, error: &HelperError) {
        let log = &self.services.log;
        log.failure(&format!("could not {action}, in chat {}", self.id), &error);
    }

    /// The connection has closed. The agent's exit follows and ends the turn.
    fn log_refused_send(&self, error: &agent_client_protocol::Error) {
        let log = &self.services.log;
        log.trouble(
            &format!("a message to the agent of chat {} was not sent", self.id),
            error,
        );
    }
}

fn recorder(resume: &ResumePoint) -> Recorder {
    Recorder::new(
        resume.chat.id.clone(),
        resume.segment.id.clone(),
        resume.next,
    )
}

/// The chat's own settings. With no mode set, or one that jdesk does not offer, the agent asks before it acts.
fn start_options(chat: &Chat, agent: &dyn Agent) -> StartOptions {
    StartOptions {
        mode: chat
            .mode
            .clone()
            .filter(|mode| agent.offers_mode(mode))
            .unwrap_or_else(|| agent.ask_first_mode().to_string()),
        model: chat.model.clone(),
        effort: chat.effort.clone(),
        is_shared: false,
    }
}

fn is_in(segment: &Segment, session: &OutsideSession) -> bool {
    segment.agent == session.agent && segment.session_id.as_ref() == Some(&session.session_id)
}

fn turn_id(state: &ChatState) -> Option<&str> {
    state.turn.as_ref().map(|turn| turn.id.as_str())
}

fn names_tool_call(event: &Event) -> bool {
    match event {
        Event::Update { changes, .. } => changes
            .iter()
            .any(|change| matches!(change, Change::ToolCall(_))),
        Event::RequestReceived { .. } => true,
        _ => false,
    }
}

/// Whether a tick did something. Most only move the time of the last one.
fn changes_more_than_the_time(before: &ChatState, after: &ChatState) -> bool {
    let before = ChatState {
        last_tick: after.last_tick,
        ..before.clone()
    };
    before != *after
}
