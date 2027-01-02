//! The supervisor of the chats: starts and wakes them, keeps to the limit on how many are awake, and passes on what
//! the API asks of them.

mod agents;
mod automatic_starts;
mod beside;
mod callers;
mod children;
mod error;
mod handover;
mod introducing;
mod look_again;
mod offers;
mod outside;
mod places;
mod plan_check;
mod prepared;
mod prompt;
mod quota_reply;
mod rebuild;
mod sign_ins;
mod summaries;
mod task;
mod text_writer;
mod versions;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use jdesk_core::adapter::RUNTIME;
use jdesk_core::agent::{Agent as AgentRules, AgentCommand};
use jdesk_core::api::ChatServersReply;
use jdesk_core::api::{
    AgentChoice, AgentSetup, ChatStartParams, FolderInspectReply, HandoverPreview, OlderChats,
    ProjectSummaryReply, ProjectUpdateCostReply, SummaryWorkReply,
};
use jdesk_core::change::{Answer, RecordWrite};
use jdesk_core::chat::{Alert, CancelTarget, Event, Refused};
use jdesk_core::mcp_use::chat_servers;
use jdesk_core::options::{ChosenOptions, Offer, OptionKind, SessionOptions, stored_commands};
use jdesk_core::project_summary::project_text;
use jdesk_core::record::{Agent, ChatStatus, HoldReason, Origin, OutsideSession, Patch, Table};
use jdesk_core::shared_server::FoundServer;
use jdesk_core::standing_question::{answer_prompt_id, answer_text};
use jdesk_store::{ContentStore, DataFolder, ResumePoint};
use serde_json::{Map, Value, json};
use tokio::sync::{Mutex as AsyncMutex, Notify, mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use self::agents::FoundAgent;
use self::automatic_starts::{AutomaticStarts, Reason};
use self::callers::Callers;
use self::offers::Asked;
use self::outside::{Opened, Outside};
use self::places::Places;
use self::plan_check::PlanChecks;
use self::prepared::{Prepared, SetUp};
use self::prompt::Prompt;
use self::summaries::Summaries;
use self::task::{ChatTask, Reply, Request};
use crate::acp::{AgentError, SideStart};
use crate::clock;
use crate::environment::Environment;
use crate::error::HelperError;
use crate::log::Log;
use crate::login_shell::LoginShell;
use crate::projects;
use crate::random;
use crate::readers::Readers;
use crate::scope::Scopes;
use crate::servers::Servers;
use crate::setup;
use crate::skills;
use crate::status::Program;
use crate::trust::{Inspection, Trust};
use crate::windows::Windows;
use crate::writer::Writer;

pub use self::agents::{Agents, InstalledAdapter};
pub use self::automatic_starts::StartCount;
pub use self::children::ChildError;
pub use self::error::ChatError;
pub use self::handover::NewAgent;
pub use self::outside::{Following, OutsideFolders};
pub use self::places::AwakeChat;
pub use self::prompt::NewPrompt;

/// How many characters a title of the user's own may have.
const LONGEST_TITLE: usize = 200;
const TICK_EVERY: Duration = Duration::from_secs(1);
/// How long the chats may take to save their turns when the helper stops.
const STOP_LIMIT: Duration = Duration::from_secs(8);
/// How much of that goes to the agents that exit by themselves once their scope is stopped.
const EXIT_LIMIT: Duration = Duration::from_secs(1);
/// How often the helper tries to end the agents of an earlier run.
const SWEEPS_AT_START: usize = 3;
const PAUSE_BETWEEN_SWEEPS: Duration = Duration::from_millis(500);
/// What the user reads on a chat whose task has panicked.
const PANIC_REASON: &str =
    "jdesk had a fault in this chat, so it stopped the agent. The next prompt starts it again.";
/// How many requests may wait for a chat that is in the middle of something.
const REQUEST_ROOM: usize = 32;

/// What each chat is started with.
pub struct Settings {
    pub readers: Arc<Readers>,
    pub writer: Writer,
    pub log: Arc<Log>,
    pub data: DataFolder,
    pub contents: Arc<ContentStore>,
    pub login_shell: LoginShell,
    /// The file with the variables of the open WSL session.
    pub session_file: PathBuf,
    pub agents: Agents,
    pub scopes: Scopes,
    pub servers: Arc<Servers>,
    /// The address of jdesk's own MCP server.
    pub own_server: String,
    pub live_limit: usize,
    pub idle: Duration,
    pub stall: Duration,
    pub outside: OutsideFolders,
    pub windows: Arc<Windows>,
}

/// What the tasks of the chats share.
pub struct Services {
    readers: Arc<Readers>,
    writer: Writer,
    log: Arc<Log>,
    data: DataFolder,
    contents: Arc<ContentStore>,
    login_shell: LoginShell,
    session_file: PathBuf,
    agents: Agents,
    scopes: Scopes,
    servers: Arc<Servers>,
    own_server: String,
    callers: Callers,
    /// Told when a turn of a chat has begun or ended, and when a chat reports something new.
    chat_moved: Notify,
    stall: Duration,
    places: Arc<Places>,
    trust: Trust,
    asked: Asked,
    plan_checks: PlanChecks,
    summaries: Summaries,
    outside: Outside,
    windows: Arc<Windows>,
    /// How many agents have been started beside the chats. Each scope needs a name of its own.
    side_agents: AtomicU32,
    automatic_starts: AutomaticStarts,
}

impl Services {
    /// The chat that a prompt was sent to, whether the prompt still waits or not.
    async fn chat_of_prompt(&self, prompt_id: &str) -> Result<Option<String>, HelperError> {
        let id = prompt_id.to_string();
        self.readers
            .read(move |reader| reader.chat_of_prompt(&id))
            .await
    }

    fn environment(&self) -> Arc<Environment> {
        self.login_shell.environment()
    }

    async fn agent(&self, kind: Agent) -> Result<Arc<dyn AgentRules>, ChatError> {
        let environment = self.environment();
        let agent = self
            .agents
            .find(kind, &environment, &self.session_file, || {
                self.automatic_starts
                    .take(kind, Reason::Versions, &self.log)
            });
        let agent = agent.await;
        agent.map_err(|problem| ChatError::AgentUnavailable(kind, problem))
    }

    /// The agent's program on this PC, also when jdesk can't use it.
    async fn installed(&self, kind: Agent) -> Option<FoundAgent> {
        let environment = self.environment();
        let found = self
            .agents
            .look_for(kind, &environment, &self.session_file, || {
                self.automatic_starts
                    .take(kind, Reason::Versions, &self.log)
            });
        found.await
    }

    /// The agents on this PC that jdesk can use.
    async fn installed_agents(&self) -> Vec<Arc<dyn AgentRules>> {
        let mut agents = Vec::new();
        for kind in Agent::ALL {
            agents.extend(self.agent(kind).await.ok());
        }
        agents
    }

    /// What the agent last offered, with its last chat's choices when they are still offered.
    async fn offer(&self, kind: Agent) -> Result<Option<Offer>, HelperError> {
        let read = self
            .readers
            .read(move |reader| Ok((reader.last_session(kind)?, reader.offer(kind)?)));
        let (last, offer) = read.await?;
        let Some((segment, chat)) = last else {
            return Ok(offer);
        };
        let mut offer = match (offer, segment.options) {
            (Some(saved), Some(options)) if saved.options.models.is_empty() => {
                Offer { options, ..saved }
            }
            (Some(saved), _) => saved,
            (None, options) => Offer {
                options: options.unwrap_or_default(),
                ..Offer::default()
            },
        };
        if let Some(commands) = segment.commands {
            offer.commands = commands;
        }
        let chosen = |option, current: Option<String>, default| {
            current
                .filter(|value| {
                    offer
                        .options
                        .choices(option)
                        .iter()
                        .any(|choice| choice.value == *value)
                })
                .or(default)
        };
        offer.chosen = if chat.agent == Some(kind) {
            ChosenOptions {
                model: chosen(OptionKind::Model, chat.model, offer.chosen.model),
                effort: chosen(OptionKind::Effort, chat.effort, offer.chosen.effort),
                mode: None,
            }
        } else {
            ChosenOptions::default()
        };
        Ok(Some(offer))
    }

    /// A missing model needs a fresh offer before a start can be refused. Without a fresh list the new session decides.
    async fn offer_for_model(
        &self,
        kind: Agent,
        model: &str,
    ) -> Result<Option<Offer>, HelperError> {
        let Some(offer) = self.offer(kind).await? else {
            return Ok(None);
        };
        if offer
            .options
            .models
            .iter()
            .any(|choice| choice.value == model)
        {
            return Ok(Some(offer));
        }
        Ok(offers::check(self, kind, None).await.ok().flatten())
    }

    /// The version that an agent with no adapter told when its last chat started.
    async fn told_version(&self, kind: Agent) -> Result<Option<String>, HelperError> {
        if !agents::tells_version_itself(kind) {
            return Ok(None);
        }
        let read = self.readers.read(move |reader| reader.last_session(kind));
        let last = read.await?;
        Ok(last.and_then(|(segment, _)| segment.adapter_version))
    }

    /// Fails for a chat that takes no prompt, and for an agent that is not there or has no such model.
    async fn check_can_take_over(
        &self,
        chat: &ResumePoint,
        to: &NewAgent,
    ) -> Result<(), ChatError> {
        if chat.chat.archived_at.is_some() {
            return Err(ChatError::Archived);
        }
        self.agent(to.agent).await?;
        let Some(model) = &to.model else {
            return Ok(());
        };
        let Some(offer) = self.offer_for_model(to.agent, model).await? else {
            return Ok(());
        };
        let models = &offer.options.models;
        if models.iter().any(|choice| choice.value == *model) {
            return Ok(());
        }
        Err(ChatError::NotOffered {
            option: OptionKind::Model,
            value: model.clone(),
        })
    }

    /// What starts an agent that works for no chat. `name` is that of its place.
    fn side_start(
        &self,
        agent: Arc<dyn AgentRules>,
        command: AgentCommand,
        name: &str,
        folder: PathBuf,
        reason: Option<Reason>,
    ) -> Result<SideStart, AgentError> {
        if let Some(reason) = reason
            && !self.automatic_starts.take(agent.kind(), reason, &self.log)
        {
            return Err(AgentError::AutomaticStartLimit);
        }
        let number = self.side_agents.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(SideStart {
            agent,
            command,
            environment: self.environment().for_agent(&self.session_file),
            folder,
            scope: self.scopes.name(name, number),
            writer: self.writer.clone(),
        })
    }
}

type Tasks = Arc<Mutex<HashMap<String, mpsc::Sender<Request>>>>;

pub struct Chats {
    services: Arc<Services>,
    /// How long a chat may do nothing before it goes to sleep.
    idle: Mutex<Duration>,
    /// One for each chat that has been asked for something since the helper started.
    tasks: Tasks,
    /// Held while a chat is made, so that a start and its repeat can't both make one.
    starting: AsyncMutex<()>,
    prepared: Prepared,
    /// Held while a chat starts a subagent in another agent, and while those of a turn are cancelled.
    starting_children: AsyncMutex<()>,
}

impl Chats {
    pub fn new(settings: Settings) -> Chats {
        let tasks = Tasks::default();
        let to_ask = Arc::clone(&tasks);
        let ask_to_sleep = move |chat_id: &str| {
            let task = lock(&to_ask).get(chat_id).cloned();
            task.is_some_and(|task| task.try_send(Request::Sleep).is_ok())
        };
        let trust = Trust::new(
            Arc::clone(&settings.readers),
            settings.writer.clone(),
            settings.login_shell.environment().home(),
        );
        let services = Services {
            trust,
            readers: settings.readers,
            writer: settings.writer,
            log: settings.log,
            data: settings.data,
            contents: settings.contents,
            login_shell: settings.login_shell,
            session_file: settings.session_file,
            agents: settings.agents,
            scopes: settings.scopes,
            servers: settings.servers,
            own_server: settings.own_server,
            callers: Callers::default(),
            chat_moved: Notify::new(),
            stall: settings.stall,
            places: Arc::new(Places::new(
                settings.live_limit,
                Box::new(ask_to_sleep),
                places::free_memory,
            )),
            asked: Asked::default(),
            plan_checks: PlanChecks::default(),
            summaries: Summaries::default(),
            outside: Outside::new(settings.outside),
            windows: settings.windows,
            side_agents: AtomicU32::new(0),
            automatic_starts: AutomaticStarts::default(),
        };
        Chats {
            services: Arc::new(services),
            idle: Mutex::new(settings.idle),
            tasks,
            starting: AsyncMutex::new(()),
            prepared: Prepared::default(),
            starting_children: AsyncMutex::new(()),
        }
    }

    pub async fn keep_time(self: Arc<Self>) {
        tokio::join!(self.tick_chats(), sign_ins::watch(&self.services));
    }

    /// Sends the tick to every chat that is awake, and puts the ones that have been idle for long to sleep.
    async fn tick_chats(self: &Arc<Self>) {
        let mut timer = tokio::time::interval(TICK_EVERY);
        timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            timer.tick().await;
            let idle = *self.idle.lock().unwrap_or_else(PoisonError::into_inner);
            self.services.places.sleep_idle(idle);
            outside::keep_time(&self.services);
            self.drop_prepared_that_sleeps();
            let awake = self.awake();
            let tasks = lock(&self.tasks);
            for chat in awake {
                if let Some(task) = tasks.get(&chat.id) {
                    // A chat with no room for it is busy, and gets the next one.
                    let _ = task.try_send(Request::Tick);
                }
            }
        }
    }

    /// Sets when a chat sleeps and how many may be awake. It counts at once, also for the chats that are awake now.
    pub fn set_limits(&self, idle: Duration, live_limit: usize) {
        *self.idle.lock().unwrap_or_else(PoisonError::into_inner) = idle;
        self.services.places.set_limit(live_limit);
    }

    pub fn automatic_starts(&self) -> Vec<StartCount> {
        self.services.automatic_starts.counts()
    }

    pub fn awake(&self) -> Vec<AwakeChat> {
        self.services.places.awake()
    }

    /// Whether a chat works now.
    pub fn is_working(&self) -> bool {
        self.services.places.is_chat_working()
    }

    /// The full path of a folder that a client named.
    pub fn folder(&self, path: &str) -> Result<PathBuf, ChatError> {
        let expanded = self.services.environment().expand_home(path);
        if !expanded.is_absolute() || !expanded.is_dir() {
            return Err(ChatError::FolderMissing(expanded));
        }
        // Without a slash at the end, so that one folder has one path.
        Ok(expanded.components().collect())
    }

    /// Lists what the folder would make the agent run without asking.
    pub async fn inspect_folder(
        &self,
        folder: &str,
        agent: Agent,
    ) -> Result<FolderInspectReply, ChatError> {
        let folder = self.folder(folder)?;
        let agent = self.services.agent(agent).await?;
        let Inspection { runs, listed } = self.services.trust.inspect(agent, &folder).await?;
        Ok(FolderInspectReply {
            folder: folder.display().to_string(),
            runs,
            listed,
        })
    }

    /// Allows the list that `listed` stands for.
    pub async fn trust_folder(
        &self,
        folder: &str,
        agent: Agent,
        listed: &str,
    ) -> Result<(), ChatError> {
        let folder = self.folder(folder)?;
        let agent = self.services.agent(agent).await?;
        if !self.services.trust.allow(agent, &folder, listed).await? {
            return Err(ChatError::FolderChanged);
        }
        Ok(())
    }

    /// Makes a chat and sends its first prompt. Gives the chat's ID once the chat and the prompt are saved.
    /// A start whose prompt was sent before gives the chat of that prompt.
    pub async fn start(&self, params: ChatStartParams) -> Result<String, ChatError> {
        let prompt = NewPrompt {
            id: params.prompt_id.clone(),
            text: params.text.clone(),
            attachments: params.attachments.clone().unwrap_or_default(),
        };
        let prompt = prompt.check(&self.services.contents).await?;
        let _starting = self.starting.lock().await;
        if let Some(chat_id) = self.services.chat_of_prompt(&prompt.id).await? {
            return Ok(chat_id);
        }

        let folder = self.folder(&params.folder)?;
        let agent = self.services.agent(params.agent).await?;
        if !self.services.trust.allows(agent, &folder).await? {
            return Err(ChatError::FolderNotTrusted);
        }

        let handover = match params.summary_id.clone() {
            Some(id) => Some(self.summary_text(id).await?),
            None => None,
        };
        let set_up = SetUp {
            folder,
            agent: params.agent,
            model: params.model,
            effort: params.effort,
            mode: params.mode,
        };
        let project_id = self.project_of(&set_up.folder).await?;
        let prepared = self.start_prepared(&set_up, &project_id, &handover, &prompt);
        if let Some(chat_id) = prepared.await {
            return Ok(chat_id);
        }

        let chat_id = random::uuid()?;
        // The place comes first, because a chat that can't start is not saved.
        self.services.places.take(&chat_id).await?;
        let saved = self
            .save_new_chat(&chat_id, &set_up, Origin::Jdesk, project_id, handover)
            .await;
        if let Err(error) = saved {
            self.services.places.give_back(&chat_id);
            return Err(error);
        }
        let into_turn = false;
        self.ask(&chat_id, |reply| Request::Prompt {
            prompt,
            into_turn,
            reply,
        })
        .await?;
        Ok(chat_id)
    }

    async fn summary_text(&self, summary_id: String) -> Result<String, ChatError> {
        let readers = &self.services.readers;
        let read = readers.read(move |reader| {
            let summary = reader.project_summary(&summary_id)?;
            let chats = match &summary {
                Some(summary) => reader.project_chats(&summary.project_id)?,
                None => Vec::new(),
            };
            Ok((summary, chats))
        });
        let (summary, chats) = read.await?;
        let summary = summary.ok_or(ChatError::UnknownSummary)?;
        Ok(project_text(&summary, |chat_id| {
            summaries::title_of(&chats, chat_id)
        }))
    }

    /// The project of the repo that the folder is in. `None` for a folder outside any repo.
    async fn project_of(&self, folder: &Path) -> Result<Option<String>, HelperError> {
        match projects::repo_of(folder).await {
            Some(repo) => Ok(Some(self.services.writer.project_of(repo).await?)),
            None => Ok(None),
        }
    }

    /// Writes the rows of a chat and starts its task. `handover` goes to the agent in front of the first prompt.
    async fn save_new_chat(
        &self,
        chat_id: &str,
        set_up: &SetUp,
        origin: Origin,
        project_id: Option<String>,
        handover: Option<String>,
    ) -> Result<(), ChatError> {
        let segment_id = random::uuid()?;
        let now = clock::now_milliseconds();
        let chat = json!({
            "project_id": project_id,
            "folder": set_up.folder,
            "origin": origin,
            "mode": set_up.mode,
            "model": set_up.model,
            "effort": set_up.effort,
            "created_at": now,
            "last_activity_at": now,
        });
        let segment = json!({
            "chat_id": chat_id,
            "position": 1,
            "agent": set_up.agent,
            "source": "live",
            "started_at": now,
            "handover_pending": handover.is_some(),
            "handover_text": handover,
        });
        let rows = vec![
            patch(Table::Chat, chat_id, chat),
            patch(Table::Segment, &segment_id, segment),
        ];
        self.services.writer.write(rows).await?;
        self.task(chat_id).await?;
        Ok(())
    }

    /// Sends a prompt, or puts it in the queue of a chat that is busy. It wakes a chat that sleeps. With `into_turn`, it goes
    /// into the turn that runs, if the agent takes it.
    pub async fn prompt(
        &self,
        chat_id: &str,
        prompt: NewPrompt,
        into_turn: bool,
    ) -> Result<(), ChatError> {
        let prompt = prompt.check(&self.services.contents).await?;
        self.ask(chat_id, |reply| Request::Prompt {
            prompt,
            into_turn,
            reply,
        })
        .await
    }

    /// Starts the agent of a chat that sleeps, ahead of a prompt that the user types.
    pub async fn wake(&self, chat_id: &str) -> Result<(), ChatError> {
        if !self.services.places.note_typing(chat_id) {
            return self.wake_ahead(chat_id).await;
        }
        // A chat keeps its place until it sleeps, so its task hears of the typing too. An answer can take a while in a chat that works.
        let task = lock(&self.tasks).get(chat_id).cloned();
        if let Some(task) = task {
            let (reply, _) = oneshot::channel();
            let _ = task.try_send(Request::WakeAhead { reply });
        }
        Ok(())
    }

    async fn wake_ahead(&self, chat_id: &str) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::WakeAhead { reply })
            .await
    }

    pub async fn release_queue(&self, chat_id: &str) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::ReleaseQueue { reply })
            .await
    }

    /// What a Windows program is started with, by way of the WSL session that is open now.
    pub fn windows_environment(&self) -> HashMap<String, String> {
        let services = &self.services;
        services.environment().for_agent(&services.session_file)
    }

    /// The MCP servers of a chat. `None` when there is no such chat.
    pub async fn servers(&self, chat_id: &str) -> Result<Option<ChatServersReply>, HelperError> {
        let id = chat_id.to_string();
        let read = self
            .services
            .readers
            .read(move |reader| Ok((reader.resume_point(&id)?, reader.server_calls(&id)?)));
        let (resume, (turns, calls)) = read.await?;
        let Some(ResumePoint { segment, .. }) = resume else {
            return Ok(None);
        };
        let calls = calls.into_iter().filter_map(|one| {
            let call = agents::reader(one.agent).server_call(&one.call)?;
            Some((one.turn, call))
        });
        let started = segment.servers.unwrap_or_default();
        Ok(Some(ChatServersReply {
            servers: chat_servers(&started, &segment.extra, calls),
            turns,
        }))
    }

    /// Has the summary model sum up a chat in the background. The chat may sleep, be archived or be from outside.
    pub async fn write_summary(&self, chat_id: &str) -> Result<(), ChatError> {
        summaries::ask(&self.services, chat_id).await
    }

    pub async fn project_summary(
        &self,
        project_id: &str,
    ) -> Result<ProjectSummaryReply, HelperError> {
        summaries::of_project(&self.services, project_id).await
    }

    /// What an update of the project's summary would take.
    pub async fn project_update_cost(
        &self,
        project_id: &str,
    ) -> Result<ProjectUpdateCostReply, HelperError> {
        summaries::cost_of_update(&self.services, project_id).await
    }

    /// Sums up the chats of a project that have a new turn, and then the project, in the background.
    pub async fn update_project_summary(&self, project_id: &str) -> Result<(), ChatError> {
        summaries::update_project(&self.services, project_id).await
    }

    /// The summaries that are being written, and the ones that were not.
    pub fn summary_work(&self) -> SummaryWorkReply {
        self.services.summaries.work()
    }

    /// What a handover to another agent would send. It changes nothing.
    pub async fn preview_handover(
        &self,
        chat_id: &str,
        to: &NewAgent,
    ) -> Result<HandoverPreview, ChatError> {
        let id = chat_id.to_string();
        let readers = &self.services.readers;
        let chat = readers.read(move |reader| reader.resume_point(&id)).await?;
        let chat = chat.ok_or(ChatError::UnknownChat)?;
        if chat.chat.state != ChatStatus::Idle {
            return Err(ChatError::Working);
        }
        self.services.check_can_take_over(&chat, to).await?;
        Ok(handover::preview(&self.services, &chat, to.agent).await?)
    }

    /// Goes on with another agent, which gets the text of the preview in front of the next prompt.
    pub async fn hand_over(
        &self,
        chat_id: &str,
        to: NewAgent,
        preview_id: String,
    ) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::HandOver {
            to,
            preview_id,
            reply,
        })
        .await
    }

    /// Makes the chat's rows again from its trace. An idle chat goes to sleep first.
    pub async fn rebuild(&self, chat_id: &str) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::Rebuild { reply }).await
    }

    /// Archives a chat or brings it back. Its agent is ended first.
    pub async fn archive(&self, chat_id: &str, archived: bool) -> Result<(), ChatError> {
        let _held = self.hold(&[chat_id.to_string()]).await?;
        let archived_at = archived.then(clock::now_milliseconds);
        let row = patch(Table::Chat, chat_id, json!({ "archived_at": archived_at }));
        self.services.writer.write(vec![row]).await?;
        Ok(())
    }

    /// Gives a chat a title of the user's own. One that is empty, or none, goes back to the agent's.
    pub async fn rename(&self, chat_id: &str, title: Option<String>) -> Result<(), ChatError> {
        let id = chat_id.to_string();
        let resume = self
            .services
            .readers
            .read(move |reader| reader.resume_point(&id))
            .await?;
        resume.ok_or(ChatError::UnknownChat)?;
        let title: Option<String> =
            title.map(|title| title.trim().chars().take(LONGEST_TITLE).collect());
        let title = title.filter(|title| !title.is_empty());
        let row = patch(Table::Chat, chat_id, json!({ "title_by_user": title }));
        self.services.writer.write(vec![row]).await?;
        Ok(())
    }

    /// Deletes a chat for good, with the chats that its turns started. Refused while one of them has work to do.
    pub async fn delete(&self, chat_id: &str) -> Result<(), ChatError> {
        let id = chat_id.to_string();
        let readers = &self.services.readers;
        let family = readers.read(move |reader| reader.family(&id)).await?;
        if family.is_empty() {
            return Err(ChatError::UnknownChat);
        }
        // What was asked of them meanwhile finds no chat once they are released.
        let _held = self.hold(&family).await?;
        self.services
            .writer
            .delete_chat(chat_id.to_string())
            .await?;
        for id in &family {
            lock(&self.tasks).remove(id);
            // The helper tries again at its next start.
            if let Err(error) = self.services.data.delete_chat_files(id) {
                let log = &self.services.log;
                log.trouble("could not delete the files of a chat", &error);
            }
        }
        self.services.chat_moved.notify_waiters();
        Ok(())
    }

    /// Puts the chats to sleep and keeps them from doing anything until the result is dropped. When one has work to do,
    /// none is held.
    async fn hold(&self, chat_ids: &[String]) -> Result<Vec<oneshot::Sender<()>>, ChatError> {
        let mut held = Vec::new();
        for id in chat_ids {
            let (keep, release) = oneshot::channel();
            self.ask(id, |reply| Request::Hold { reply, release })
                .await?;
            held.push(keep);
        }
        Ok(held)
    }

    /// Sets the chat's model, effort level or mode. A chat that sleeps gets it at its next start.
    pub async fn set_option(
        &self,
        chat_id: &str,
        option: OptionKind,
        value: String,
    ) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::SetOption {
            option,
            value,
            reply,
        })
        .await
    }

    /// Call it when a client asks for the figures of the plans. An agent that tells them only when it is asked, and whose
    /// figures are old, is asked in the background. `quota_changed` tells every client once it has answered.
    pub fn refresh_plans(&self) {
        plan_check::when_asked(&self.services);
    }

    /// Call it when a client opens the chat list. A list of the sessions from outside that is old is made again.
    pub fn list_outside_if_old(&self) {
        outside::list_if_old(&self.services);
    }

    /// Asks each agent for its sessions now. Gives the agents that did not answer.
    pub async fn refresh_outside(&self) -> Vec<Agent> {
        outside::refresh(&self.services).await
    }

    /// Brings a session from outside in, or what is new in it. Gives the ID of its chat.
    pub async fn read_outside(&self, session_id: &str) -> Result<String, ChatError> {
        match outside::read(&self.services, session_id).await? {
            Opened::New(chat_id) => Ok(chat_id),
            Opened::Known(chat_id) => {
                self.bring_in(&chat_id, true, None).await?;
                Ok(chat_id)
            }
        }
    }

    /// Gives the chat the model and the effort level that its session last ran on, unless the user chose others.
    pub async fn note_told_options(&self, chat_id: &str) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::NoteToldOptions { reply })
            .await
    }

    /// Names the program that has the chat's session open, when it can be closed from here.
    pub async fn closable_holder(&self, chat_id: &str) -> Result<Option<String>, ChatError> {
        let session = self.outside_session(chat_id).await?;
        Ok(outside::closable(&self.services, &session).await)
    }

    /// Closes the program that has the chat's session open, and makes sure that the session is free then.
    pub async fn close_holder(&self, chat_id: &str, holder: &str) -> Result<(), ChatError> {
        let session = self.outside_session(chat_id).await?;
        outside::close(&self.services, &session, holder).await
    }

    async fn outside_session(&self, chat_id: &str) -> Result<OutsideSession, ChatError> {
        let id = chat_id.to_string();
        let readers = &self.services.readers;
        let session = readers.read(move |reader| reader.session_of_chat(&id));
        session.await?.ok_or(ChatError::Own)
    }

    /// Brings in what other programs have added to the chat's session. A chat that works is left as it is.
    async fn bring_in(
        &self,
        chat_id: &str,
        is_forced: bool,
        reason: Option<Reason>,
    ) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::BringIn {
            is_forced,
            reason,
            reply,
        })
        .await
    }

    /// Whether what is new in the chat's session can be read again and again.
    async fn can_follow(&self, chat_id: &str) -> bool {
        let id = chat_id.to_string();
        let readers = &self.services.readers;
        let session = readers.read(move |reader| reader.session_of_chat(&id));
        let session = session.await.ok().flatten();
        session.is_some_and(|session| self.services.outside.can_read(session.agent))
    }

    /// Archives a session that is not a chat yet, by making it one.
    pub async fn archive_outside(&self, session_id: &str) -> Result<(), ChatError> {
        let (Opened::New(chat_id) | Opened::Known(chat_id)) =
            outside::add_unread(&self.services, session_id).await?;
        self.archive(&chat_id, true).await
    }

    /// Turns the background read of the messages of every chat from outside on or off.
    pub fn read_older_chats(&self, is_on: bool) {
        outside::set_reads_older(&self.services, is_on);
    }

    pub async fn older_chats(&self) -> Result<Option<OlderChats>, HelperError> {
        outside::progress(&self.services).await
    }

    /// Goes on with a chat from outside in a copy of its session. The agent makes the copy when the first prompt goes out.
    pub async fn fork_outside(&self, chat_id: &str) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::Fork { reply }).await
    }

    /// Keeps a chat from outside in step with its session, until the result is dropped.
    pub fn follow_outside(self: &Arc<Self>, chat_id: String) -> Following {
        outside::follow(Arc::clone(self), chat_id)
    }

    /// Every agent with its saved offer, while old offers are checked in the background.
    pub async fn agents(&self) -> Result<Vec<AgentChoice>, HelperError> {
        let mut choices = Vec::new();
        let mut stale = Vec::new();
        let mut missing = Vec::new();
        for kind in Agent::ALL {
            let offer = self.services.offer(kind).await?;
            let readers = &self.services.readers;
            let account = readers.read(move |reader| {
                Ok((
                    reader.plan(kind)?,
                    reader.is_signed_in(kind)?,
                    reader.offer_seen_at(kind)?,
                ))
            });
            let (plan, is_signed_in, seen_at) = account.await?;
            let (agent, problem) = match self.services.agent(kind).await {
                Ok(agent) => (Some(agent), None),
                Err(ChatError::AgentUnavailable(_, problem)) => (None, Some(problem)),
                Err(_) => (None, None),
            };
            if problem.as_ref().is_some_and(look_again::may_help) {
                missing.push(kind);
            }
            let installed = self.services.installed(kind).await;
            let version = installed.and_then(|installed| installed.version);
            let tested = self.services.agents.tested_version(kind);
            let tested = tested.filter(|tested| version.is_some_and(|version| version > *tested));
            if (offers::is_old(seen_at) || is_signed_in.is_none()) && agent.is_some() {
                stale.push(kind);
            }
            let offered = offer.unwrap_or_default();
            let mut choice = AgentChoice {
                agent: kind,
                is_available: agent.is_some(),
                problem,
                plan,
                version: match version {
                    Some(version) => Some(version.to_string()),
                    None => self.services.told_version(kind).await?,
                },
                tested_version: tested.map(|version| version.to_string()),
                is_signed_in,
                sign_in_command: agent
                    .as_ref()
                    .map(|agent| agent.sign_in_command().to_string()),
                options: offered.options,
                commands: offered.commands,
                model: offered.chosen.model,
                effort: offered.chosen.effort,
                mode: agent
                    .as_ref()
                    .map(|agent| agent.ask_first_mode().to_string()),
            };
            if let Some(agent) = agent {
                let home = self.services.environment().home();
                skills::mark(&mut choice.commands, agent.as_ref(), home.as_deref());
            }
            choices.push(choice);
        }
        offers::ask_in_background(&self.services, stale);
        look_again::in_background(&self.services, missing);
        Ok(choices)
    }

    /// `node` and the programs of the agents, for `jdesk status`.
    pub async fn programs(&self) -> Vec<Program> {
        let Services {
            agents,
            session_file,
            ..
        } = self.services.as_ref();
        let environment = self.services.environment();
        let node = environment.find_program(RUNTIME);
        let version = match &node {
            Some(path) => agents.version_of(path, &environment, session_file).await,
            None => None,
        };
        let mut programs = vec![Program {
            name: RUNTIME.to_string(),
            path: node.map(|path| path.display().to_string()),
            version: version.map(|version| version.to_string()),
            ..Program::default()
        }];
        for kind in Agent::ALL {
            let mut program = Program {
                name: agents::program_of(kind).to_string(),
                is_agent: true,
                ..Program::default()
            };
            if let Some(installed) = self.services.installed(kind).await {
                program.path = Some(installed.path.display().to_string());
                program.version = installed.version.map(|version| version.to_string());
                let problem = installed.problem;
                let error = problem.map(|problem| ChatError::AgentUnavailable(kind, problem));
                program.problem = error.map(|error| error.to_string());
            }
            programs.push(program);
        }
        programs
    }

    /// Has the agent open a session with no prompt, which tells whether it is signed in.
    pub async fn check_agent(&self, kind: Agent) -> Result<(), ChatError> {
        offers::check(&self.services, kind, None).await.map(|_| ())
    }

    /// What the user has set up in each agent that is installed.
    pub async fn setup(&self) -> Result<Vec<AgentSetup>, HelperError> {
        let Some(home) = self.services.environment().home() else {
            return Ok(Vec::new());
        };
        let agents = self.services.installed_agents().await;
        let log = Arc::clone(&self.services.log);
        let handed = self.services.servers.handed(agents.clone()).await?;
        tokio::task::spawn_blocking(move || setup::read(agents, &handed.servers, &home, &log))
            .await
            .map_err(HelperError::Task)
    }

    /// The MCP servers that the user has set up in the agents that are installed.
    pub async fn found_servers(&self) -> Result<Vec<FoundServer>, HelperError> {
        let agents = self.services.installed_agents().await;
        self.services.servers.found(agents).await
    }

    /// Switches a server that `agent` has on or off for every agent. False when it can't be switched on.
    pub async fn share_server(
        &self,
        server: String,
        agent: Agent,
        is_on: bool,
    ) -> Result<bool, HelperError> {
        let agents = self.services.installed_agents().await;
        let servers = &self.services.servers;
        servers.share(agents, server, agent, is_on).await
    }

    pub async fn remove_prompt(&self, chat_id: &str, prompt_id: String) -> Result<(), ChatError> {
        self.send_event(chat_id, Event::PromptRemoved { prompt_id })
            .await
    }

    /// Cancels the turn with the subagents that it started in other agents, or the work left in the background when
    /// `turn_id` is `None`.
    pub async fn cancel(&self, chat_id: &str, turn_id: Option<String>) -> Result<(), ChatError> {
        let target = turn_id
            .clone()
            .map_or(CancelTarget::BackgroundWork, CancelTarget::Turn);
        self.send_event(chat_id, Event::CancelAsked(target)).await?;
        // The turn itself is cancelled by now, whatever becomes of its subagents.
        if let Some(turn_id) = turn_id
            && let Err(error) = self.cancel_children(chat_id, turn_id).await
        {
            let log = &self.services.log;
            log.failure("could not cancel the subagents of a turn", &error);
        }
        Ok(())
    }

    /// Answers an approval or a question, which is a row of `table`. The first answer wins.
    pub async fn answer(&self, table: Table, id: String, answer: Answer) -> Result<(), ChatError> {
        let row_id = id.clone();
        let request = self
            .services
            .readers
            .read(move |reader| reader.agent_request(table, &row_id))
            .await?
            .ok_or(ChatError::UnknownRequest)?;
        if request.answered_at.is_some() {
            return Err(Refused::RequestNotOpen.into());
        }
        if let Answer::Chosen { option_id } = &answer {
            let options = request.options.as_array();
            let is_offered = options
                .is_some_and(|options| options.iter().any(|one| one["optionId"] == *option_id));
            if !is_offered {
                return Err(ChatError::UnknownOption(option_id.clone()));
            }
        }
        if let (Some(message), Answer::Filled { values }) = (&request.standing_message, &answer)
            && let Some(text) = answer_text(message, &request.options, values)
        {
            let prompt = Prompt {
                id: answer_prompt_id(&id),
                text,
                attachments: Vec::new(),
            };
            let answered = |reply| Request::AnswerWithPrompt {
                question_id: id,
                answer,
                prompt,
                reply,
            };
            return self.ask(&request.chat_id, answered).await;
        }
        // A standing question whose form was sent back empty is as good as declined.
        let answer = match request.standing_message {
            Some(_) => Answer::Declined,
            None => answer,
        };
        let event = Event::RequestAnswered { row_id: id, answer };
        self.send_event(&request.chat_id, event).await
    }

    /// Takes note that the user has seen the chat up to a change number. The number never goes down.
    pub async fn mark_seen(&self, chat_id: &str, change: i64) -> Result<(), ChatError> {
        let id = chat_id.to_string();
        let (resume, newest) = self
            .services
            .readers
            .read(move |reader| Ok((reader.resume_point(&id)?, reader.change()?)))
            .await?;
        let chat = resume.ok_or(ChatError::UnknownChat)?.chat;
        let seen = change.min(newest);
        if seen > chat.seen_change {
            let row = patch(Table::Chat, chat_id, json!({ "seen_change": seen }));
            self.services.writer.write(vec![row]).await?;
        }
        Ok(())
    }

    /// Ends every agent, starts no new one, and waits until each chat has saved that its turn was cut short.
    /// What is not saved in time is put right when the helper next starts.
    pub async fn stop(&self) {
        self.services.places.close();
        self.end_scopes().await;
        let save = async {
            // Most agents are gone now, and their chats hear what they said last before they hear of the exit.
            let sleep = self.services.places.wait_until_all_sleep();
            let _ = tokio::time::timeout(EXIT_LIMIT, sleep).await;
            let ids: Vec<String> = lock(&self.tasks).keys().cloned().collect();
            let finish = |id: String| async move {
                let _ = self.ask(&id, |reply| Request::Finish { reply }).await;
            };
            join_all(ids.into_iter().map(finish)).await;
        };
        if tokio::time::timeout(STOP_LIMIT, save).await.is_err() {
            let log = &self.services.log;
            log.warn("stopped before every chat had saved its last turn");
        }
        // systemd may have made a scope after the first look.
        self.end_scopes().await;
    }

    /// Ends the agents that an earlier run left. Call it before the first chat starts: process numbers begin again
    /// with each run, so the next start of a chat needs the name of a scope that is left.
    pub async fn end_agents_left_running(&self) {
        for sweep in 0..SWEEPS_AT_START {
            if sweep > 0 {
                tokio::time::sleep(PAUSE_BETWEEN_SWEEPS).await;
            }
            if self.end_scopes().await {
                return;
            }
        }
        let log = &self.services.log;
        log.error("agents of an earlier run may still be there, and their chats can't start then");
    }

    /// Goes over the slash commands and the modes that were stored, so a chat that sleeps also shows which commands are
    /// the user's own skills now, and every mode it can run in. An agent lists these again only when its session next opens.
    pub async fn refresh_stored_offers(&self) -> Result<(), HelperError> {
        let read = self.services.readers.read(|reader| reader.stored_offers());
        let home = self.services.environment().home();
        for stored in read.await? {
            let Ok(agent) = self.services.agent(stored.agent).await else {
                continue;
            };
            let mut fields = Map::new();
            if !stored.commands.is_null() {
                let mut commands = stored_commands(&stored.commands);
                skills::mark(&mut commands, agent.as_ref(), home.as_deref());
                insert_changed(&mut fields, "commands", json!(commands), &stored.commands);
            }
            if let Ok(mut options) =
                serde_json::from_value::<SessionOptions>(stored.options.clone())
            {
                agent.complete_modes(&mut options.modes);
                insert_changed(&mut fields, "options", json!(options), &stored.options);
            }
            // One write for each, so the segments keep their order.
            if !fields.is_empty() {
                let patch = patch(Table::Segment, &stored.segment_id, Value::Object(fields));
                self.services.writer.write(vec![patch]).await?;
            }
        }
        Ok(())
    }

    /// Ends the scope of every chat. Gives false when one may be left.
    async fn end_scopes(&self) -> bool {
        let log = &self.services.log;
        let ended = match self.services.scopes.end_all().await {
            Ok(ended) => ended,
            Err(error) => {
                log.trouble("could not look for agents left running", &error);
                return false;
            }
        };
        if ended.count > 0 {
            log.info(&format!("ended the agents of {} chats", ended.count));
        }
        for error in &ended.errors {
            log.trouble("could not end an agent", &error);
        }
        ended.errors.is_empty()
    }

    async fn send_event(&self, chat_id: &str, event: Event) -> Result<(), ChatError> {
        let event = Box::new(event);
        self.ask(chat_id, |reply| Request::Event { event, reply })
            .await
    }

    async fn ask(
        &self,
        chat_id: &str,
        request: impl FnOnce(Reply) -> Request,
    ) -> Result<(), ChatError> {
        let task = self.task(chat_id).await?;
        let (reply, answer) = oneshot::channel();
        let stopped = || HelperError::Refused("the chat's task has stopped".to_string());
        task.send(request(reply)).await.map_err(|_| stopped())?;
        answer.await.map_err(|_| stopped())?
    }

    /// The task of a chat, which is started when the chat is first asked for something.
    async fn task(&self, chat_id: &str) -> Result<mpsc::Sender<Request>, ChatError> {
        if let Some(task) = lock(&self.tasks).get(chat_id) {
            return Ok(task.clone());
        }
        let id = chat_id.to_string();
        let resume = self
            .services
            .readers
            .read(move |reader| reader.resume_point(&id))
            .await?
            .ok_or(ChatError::UnknownChat)?;
        // Another request may have started it since. What was read then is as old as the chat's last write.
        let mut tasks = lock(&self.tasks);
        let task = tasks.entry(chat_id.to_string()).or_insert_with(|| {
            let (task, requests) = mpsc::channel(REQUEST_ROOM);
            let chat = ChatTask::new(Arc::clone(&self.services), resume);
            let running = tokio::spawn(chat.run(requests));
            tokio::spawn(watch(
                Arc::clone(&self.services),
                Arc::clone(&self.tasks),
                chat_id.to_string(),
                running,
            ));
            task
        });
        Ok(task.clone())
    }
}

/// Waits for the end of a chat's task. When that is a panic, the chat goes to sleep with the reason on it, and the next
/// request gives it a new task.
async fn watch(services: Arc<Services>, tasks: Tasks, chat_id: String, running: JoinHandle<()>) {
    let has_panicked = running.await.is_err_and(|error| error.is_panic());
    if !has_panicked {
        return;
    }
    let log = &services.log;
    log.error(&format!(
        "the task of chat {chat_id} has panicked. The crashes folder has the place"
    ));
    // A new task counts its processes from one again, so the names have to be free first.
    match services.scopes.end_chat(&chat_id).await {
        Ok(ended) => {
            for error in &ended.errors {
                log.failure("could not end a chat's scope", &error);
            }
        }
        Err(error) => log.failure("could not look for a chat's scope", &error),
    }
    if let Err(error) = save_panic(&services, &chat_id).await {
        log.failure(&format!("could not save the end of chat {chat_id}"), &error);
    }
    lock(&tasks).remove(&chat_id);
    services.places.give_back(&chat_id);
    services.windows.tell(&chat_id, Alert::AgentStopped);
    services.chat_moved.notify_waiters();
}

/// Marks what the chat was doing as cut short, and says why on the chat.
async fn save_panic(services: &Services, chat_id: &str) -> Result<(), HelperError> {
    let cut_short = RecordWrite::CutShort {
        chat_id: chat_id.to_string(),
    };
    let now = clock::now_milliseconds();
    services.writer.record(vec![cut_short], now).await?;
    let id = chat_id.to_string();
    let resume = services
        .readers
        .read(move |reader| reader.resume_point(&id))
        .await?;
    let has_question = resume
        .as_ref()
        .is_some_and(|resume| !resume.standing_questions.is_empty());
    let has_queue = resume.is_some_and(|resume| !resume.queue.is_empty());
    let fields = json!({
        "state": if has_question { ChatStatus::Question } else { ChatStatus::Idle },
        "last_error": PANIC_REASON,
        "queue_held": has_queue,
        "queue_held_reason": has_queue.then_some(HoldReason::AgentStopped),
    });
    let row = patch(Table::Chat, chat_id, fields);
    services.writer.write(vec![row]).await?;
    Ok(())
}

fn lock(tasks: &Tasks) -> MutexGuard<'_, HashMap<String, mpsc::Sender<Request>>> {
    tasks.lock().unwrap_or_else(PoisonError::into_inner)
}

fn patch(table: Table, id: &str, fields: Value) -> Patch {
    let fields = match fields {
        Value::Object(fields) => fields,
        _ => serde_json::Map::new(),
    };
    Patch {
        table,
        id: id.to_string(),
        fields,
    }
}

fn insert_changed(fields: &mut Map<String, Value>, name: &str, value: Value, stored: &Value) {
    if value != *stored {
        fields.insert(name.to_string(), value);
    }
}

#[cfg(test)]
mod tests {
    use jdesk_store::{Database, RecordWriter};
    use tokio::process::Command;

    use super::*;
    use crate::config::Instance;
    use crate::windows::{Links, PowerShell};

    /// A supervisor with one saved chat that has a turn open and a prompt waiting.
    async fn chats(parent: &Path) -> Chats {
        let data = DataFolder::open(&parent.join("jdesk_test")).unwrap();
        let log = Arc::new(Log::open(&data.logs(), 1024 * 1024).unwrap());
        let mut database = Database::open(&data).unwrap();
        let rows = [
            patch(
                Table::Chat,
                "chat",
                json!({ "folder": "/work", "origin": "jdesk", "created_at": 1, "last_activity_at": 1, "state": "working" }),
            ),
            patch(
                Table::Segment,
                "segment",
                json!({ "chat_id": "chat", "position": 1, "agent": "claude", "source": "live", "started_at": 1 }),
            ),
            patch(
                Table::Turn,
                "turn",
                json!({ "segment_id": "segment", "position": 1, "kind": "prompt", "status": "running", "started_at": 1 }),
            ),
            patch(
                Table::QueuedPrompt,
                "next",
                json!({ "chat_id": "chat", "position": 1, "text": "Go on", "created_at": 1 }),
            ),
        ];
        database.write(&rows).unwrap();
        let contents = Arc::new(ContentStore::new(&data));
        let record = RecordWriter::new(contents.clone());
        let (writer, _) = Writer::start(database, record, contents.clone(), log.clone());
        let no_shell = Path::new("/usr/bin/false");
        let (login_shell, _) = LoginShell::open(no_shell.into(), parent.join("none")).await;
        let environment = login_shell.environment();
        let readers = Arc::new(Readers::new(data.clone()));
        let servers = Servers::new(
            &data,
            environment.clone(),
            readers.clone(),
            writer.clone(),
            log.clone(),
        );
        let power_shell = PowerShell::new(
            Instance::Test,
            None,
            environment.as_ref().clone(),
            parent.join("none"),
        );
        let (windows, _) = Windows::new(
            Arc::clone(&readers),
            Arc::clone(&log),
            power_shell,
            Links::new(Instance::Test, String::new()),
            Instance::Test,
            jdesk_core::settings::Settings::default(),
        );
        Chats::new(Settings {
            readers,
            writer,
            log,
            contents,
            login_shell,
            session_file: parent.join("none"),
            agents: Agents::new(None, None),
            scopes: Scopes::new(Instance::Test, data.root()),
            servers: Arc::new(servers),
            own_server: "http://127.0.0.1:1/mcp".to_string(),
            data,
            live_limit: 1,
            idle: Duration::from_secs(60),
            stall: Duration::from_secs(60),
            outside: OutsideFolders::default(),
            windows: Arc::new(windows),
        })
    }

    #[tokio::test]
    async fn a_chat_whose_task_panics_sleeps_and_can_be_asked_again() {
        let parent = tempfile::tempdir().unwrap();
        let chats = chats(parent.path()).await;
        chats.services.places.take("chat").await.unwrap();
        let (task, _requests) = mpsc::channel(1);
        lock(&chats.tasks).insert("chat".to_string(), task);
        let scope = chats.services.scopes.name("chat", 1);
        let mut agent = Command::new("systemd-run")
            .args(["--user", "--scope", "--collect", "--quiet", "--unit"])
            .args([scope.as_str(), "/usr/bin/sleep", "600"])
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let cgroup = format!("/proc/{}/cgroup", agent.id().unwrap());
        while !std::fs::read_to_string(&cgroup).unwrap().contains(&scope) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        let running = tokio::spawn(async { panic!("a made-up fault") });
        let services = Arc::clone(&chats.services);
        let tasks = Arc::clone(&chats.tasks);
        watch(services, tasks, "chat".to_string(), running).await;

        let ended = tokio::time::timeout(Duration::from_secs(5), agent.wait()).await;
        assert!(ended.is_ok(), "the agent still runs");
        assert_eq!(chats.awake(), []);
        let readers = &chats.services.readers;
        let resume = readers.read(|reader| reader.resume_point("chat")).await;
        let resume = resume.unwrap();
        let chat = resume.unwrap().chat;
        assert_eq!(chat.state, ChatStatus::Idle);
        assert_eq!(chat.last_error.as_deref(), Some(PANIC_REASON));
        assert_eq!(chat.queue_held_reason, Some(HoldReason::AgentStopped));
        assert_eq!(chat.turn_started_at, None);
        // A new task answers.
        let prompt = "next".to_string();
        chats.remove_prompt("chat", prompt).await.unwrap();
    }
}
