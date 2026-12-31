//! The supervisor of the chats: starts and wakes them, keeps to the limit on how many are awake, and passes on what
//! the API asks of them.

mod agents;
mod error;
mod places;
mod prompt;
mod task;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use jdesk_core::agent::Agent as AgentRules;
use jdesk_core::api::{AgentChoice, ChatStartParams, FolderInspectReply};
use jdesk_core::change::Answer;
use jdesk_core::chat::{CancelTarget, Event, Refused};
use jdesk_core::options::{OptionKind, SessionOptions};
use jdesk_core::record::{Agent, Patch, Table};
use jdesk_store::{ContentStore, DataFolder};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;

use self::places::Places;
use self::task::{ChatTask, Reply, Request};
use crate::clock;
use crate::environment::Environment;
use crate::error::HelperError;
use crate::log::Log;
use crate::projects;
use crate::random;
use crate::readers::Readers;
use crate::scope::Scopes;
use crate::trust::{Inspection, Trust};
use crate::writer::Writer;

pub use self::agents::Agents;
pub use self::error::ChatError;
pub use self::places::AwakeChat;
pub use self::prompt::NewPrompt;

const TICK_EVERY: Duration = Duration::from_secs(1);
/// How long the chats may take to save their turns when the helper stops.
const STOP_LIMIT: Duration = Duration::from_secs(8);
/// How much of that goes to the agents that exit by themselves once their scope is stopped.
const EXIT_LIMIT: Duration = Duration::from_secs(1);
/// How often the helper tries to end the agents of an earlier run.
const SWEEPS_AT_START: usize = 3;
const PAUSE_BETWEEN_SWEEPS: Duration = Duration::from_secs(1);
/// How many requests may wait for a chat that is in the middle of something.
const REQUEST_ROOM: usize = 32;

/// What each chat is started with.
pub struct Settings {
    pub readers: Arc<Readers>,
    pub writer: Writer,
    pub log: Arc<Log>,
    pub data: DataFolder,
    pub contents: Arc<ContentStore>,
    pub environment: Environment,
    /// The file with the variables of the open WSL session.
    pub session_file: PathBuf,
    pub agents: Agents,
    pub scopes: Scopes,
    pub live_limit: usize,
    pub idle: Duration,
    pub stall: Duration,
}

/// What the tasks of the chats share.
pub struct Services {
    readers: Arc<Readers>,
    writer: Writer,
    log: Arc<Log>,
    data: DataFolder,
    contents: Arc<ContentStore>,
    environment: Environment,
    session_file: PathBuf,
    agents: Agents,
    scopes: Scopes,
    stall: Duration,
    places: Places,
    trust: Trust,
}

type Tasks = Arc<Mutex<HashMap<String, mpsc::Sender<Request>>>>;

pub struct Chats {
    services: Arc<Services>,
    idle: Duration,
    /// One for each chat that has been asked for something since the helper started.
    tasks: Tasks,
}

impl Chats {
    pub fn new(settings: Settings) -> Chats {
        let tasks = Tasks::default();
        let to_ask = Arc::clone(&tasks);
        let ask_to_sleep = move |chat_id: &str| {
            let task = lock(&to_ask).get(chat_id).cloned();
            task.is_some_and(|task| task.try_send(Request::Sleep).is_ok())
        };
        let trust = Trust::new(Arc::clone(&settings.readers), settings.writer.clone());
        let services = Services {
            trust,
            readers: settings.readers,
            writer: settings.writer,
            log: settings.log,
            data: settings.data,
            contents: settings.contents,
            environment: settings.environment,
            session_file: settings.session_file,
            agents: settings.agents,
            scopes: settings.scopes,
            stall: settings.stall,
            places: Places::new(
                settings.live_limit,
                Box::new(ask_to_sleep),
                places::free_memory,
            ),
        };
        Chats {
            services: Arc::new(services),
            idle: settings.idle,
            tasks,
        }
    }

    /// Sends the tick to every chat that is awake, and puts the ones that have been idle for long to sleep.
    pub async fn keep_time(self: Arc<Self>) {
        let mut timer = tokio::time::interval(TICK_EVERY);
        timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            timer.tick().await;
            self.services.places.sleep_idle(self.idle);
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

    pub fn awake(&self) -> Vec<AwakeChat> {
        self.services.places.awake()
    }

    /// The full path of a folder that a client named.
    pub fn folder(&self, path: &str) -> Result<PathBuf, ChatError> {
        let expanded = self.services.environment.expand_home(path);
        if !expanded.is_absolute() || !expanded.is_dir() {
            return Err(ChatError::FolderMissing(expanded));
        }
        // Without a slash at the end, so that one folder has one path.
        Ok(expanded.components().collect())
    }

    fn agent(&self, kind: Agent) -> Result<Arc<dyn AgentRules>, ChatError> {
        let agent = self.services.agents.find(kind);
        agent.ok_or(ChatError::AgentUnavailable(kind))
    }

    /// Lists what the folder would make the agent run without asking.
    pub async fn inspect_folder(
        &self,
        folder: &str,
        agent: Agent,
    ) -> Result<FolderInspectReply, ChatError> {
        let folder = self.folder(folder)?;
        let agent = self.agent(agent)?;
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
        let agent = self.agent(agent)?;
        if !self.services.trust.allow(agent, &folder, listed).await? {
            return Err(ChatError::FolderChanged);
        }
        Ok(())
    }

    /// Makes a chat and sends its first prompt. Gives the chat's ID once the chat and the prompt are saved.
    pub async fn start(&self, params: ChatStartParams) -> Result<String, ChatError> {
        let prompt = NewPrompt {
            text: params.text.clone(),
            attachments: params.attachments.clone().unwrap_or_default(),
        };
        let prompt = prompt.check(&self.services.contents).await?;
        let folder = self.folder(&params.folder)?;
        let agent = self.agent(params.agent)?;
        if !self.services.trust.allows(agent, &folder).await? {
            return Err(ChatError::FolderNotTrusted);
        }

        let chat_id = random::uuid()?;
        // The place comes first, because a chat that can't start is not saved.
        self.services.places.take(&chat_id).await?;
        if let Err(error) = self.save_new_chat(&chat_id, &folder, &params).await {
            self.services.places.give_back(&chat_id);
            return Err(error);
        }
        self.ask(&chat_id, |reply| Request::Prompt { prompt, reply })
            .await?;
        Ok(chat_id)
    }

    /// Writes the rows of a chat and starts its task.
    async fn save_new_chat(
        &self,
        chat_id: &str,
        folder: &Path,
        params: &ChatStartParams,
    ) -> Result<(), ChatError> {
        let project_id = match projects::repo_of(folder).await {
            Some(repo) => Some(self.services.writer.project_of(repo).await?),
            None => None,
        };
        let segment_id = random::uuid()?;
        let now = clock::now_milliseconds();
        let chat = json!({
            "project_id": project_id,
            "folder": folder,
            "origin": "jdesk",
            "mode": params.mode,
            "model": params.model,
            "effort": params.effort,
            "created_at": now,
            "last_activity_at": now,
        });
        let segment = json!({
            "chat_id": chat_id,
            "position": 1,
            "agent": params.agent,
            "source": "live",
            "started_at": now,
        });
        let rows = vec![
            patch(Table::Chat, chat_id, chat),
            patch(Table::Segment, &segment_id, segment),
        ];
        self.services.writer.write(rows).await?;
        self.task(chat_id).await?;
        Ok(())
    }

    /// Sends a prompt, or puts it in the queue of a chat that is busy. It wakes a chat that sleeps.
    pub async fn prompt(&self, chat_id: &str, prompt: NewPrompt) -> Result<(), ChatError> {
        let prompt = prompt.check(&self.services.contents).await?;
        self.ask(chat_id, |reply| Request::Prompt { prompt, reply })
            .await
    }

    pub async fn release_queue(&self, chat_id: &str) -> Result<(), ChatError> {
        self.ask(chat_id, |reply| Request::ReleaseQueue { reply })
            .await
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

    /// Every agent, with what its last session offered.
    pub async fn agents(&self) -> Result<Vec<AgentChoice>, HelperError> {
        let mut choices = Vec::new();
        for kind in Agent::ALL {
            let last = self
                .services
                .readers
                .read(move |reader| reader.last_session(kind))
                .await?;
            let agent = self.services.agents.find(kind);
            let mut choice = AgentChoice {
                agent: kind,
                is_available: agent.is_some(),
                options: SessionOptions::default(),
                commands: Vec::new(),
                model: None,
                effort: None,
                mode: agent.map(|agent| agent.ask_first_mode().to_string()),
            };
            if let Some((segment, chat)) = last {
                choice.options = segment.options.unwrap_or_default();
                choice.commands = segment.commands.unwrap_or_default();
                choice.model = chat.model;
                choice.effort = chat.effort;
            }
            choices.push(choice);
        }
        Ok(choices)
    }

    pub async fn remove_prompt(&self, chat_id: &str, prompt_id: String) -> Result<(), ChatError> {
        self.send_event(chat_id, Event::PromptRemoved { prompt_id })
            .await
    }

    /// Cancels the turn, or the work left in the background when `turn_id` is `None`.
    pub async fn cancel(&self, chat_id: &str, turn_id: Option<String>) -> Result<(), ChatError> {
        let target = turn_id.map_or(CancelTarget::BackgroundWork, CancelTarget::Turn);
        self.send_event(chat_id, Event::CancelAsked(target)).await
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
        for _ in 0..SWEEPS_AT_START {
            if self.end_scopes().await {
                return;
            }
            tokio::time::sleep(PAUSE_BETWEEN_SWEEPS).await;
        }
        let log = &self.services.log;
        log.error("agents of an earlier run are still there, and their chats can't start");
    }

    /// Ends the scope of every chat. Gives false when one may be left.
    async fn end_scopes(&self) -> bool {
        let log = &self.services.log;
        let ended = match self.services.scopes.end_all().await {
            Ok(ended) => ended,
            Err(error) => {
                log.warn(&format!("could not look for agents left running: {error}"));
                return false;
            }
        };
        if ended.count > 0 {
            log.info(&format!("ended the agents of {} chats", ended.count));
        }
        for error in &ended.errors {
            log.warn(&format!("could not end an agent: {error}"));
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
            tokio::spawn(chat.run(requests));
            task
        });
        Ok(task.clone())
    }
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
