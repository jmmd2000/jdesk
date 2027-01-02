//! Has chats and projects summed up, one after the other, on a task of its own.
//!
//! A summary is made from the chat's record, so the chat itself is left alone and need not be awake.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jdesk_core::api::{
    ChatToSumUp, FailedSummary, HelperEvent, ProjectSummaryReply, ProjectUpdateCostReply,
    SummaryWorkReply,
};
use jdesk_core::project_summary::{
    ProjectSummary, SummedUpChat, done_prompts, read_done, sections,
};
use jdesk_core::record::Table;
use jdesk_core::settings::{ChosenModel, SummarySettings};
use jdesk_core::summary::{
    LONGEST_PART, chat_parts, join_prompt, part_prompt, read_reply, whole_prompt,
};
use jdesk_store::ProjectChat;
use serde_json::json;
use tokio::time::Instant;

use super::error::ChatError;
use super::places::SidePlace;
use super::{Services, patch, text_writer};
use crate::clock;
use crate::error::HelperError;
use crate::random;

/// How long a summary waits while every place is taken by a chat that works.
const PLACE_LIMIT: Duration = Duration::from_secs(10 * 60);
const PLACE_PAUSE: Duration = Duration::from_secs(5);

/// The summaries that are asked for.
#[derive(Default)]
pub struct Summaries(Mutex<Work>);

#[derive(Default)]
struct Work {
    /// The first is the one that is written now.
    asked: VecDeque<Asked>,
    /// Why the last summary was not written, or not made of every chat.
    failed: BTreeMap<Job, String>,
    /// The chats' summaries that each project's own was last made from by itself, whatever came of it.
    tried: BTreeMap<String, Vec<String>>,
}

/// What a summary is written of, by its ID.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Job {
    Chat(String),
    Project(String),
}

struct Asked {
    job: Job,
    at: i64,
    reason: Option<super::Reason>,
}

impl Summaries {
    fn lock(&self) -> MutexGuard<'_, Work> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The chats that are summed up, and the ones that were not.
    pub fn work(&self) -> SummaryWorkReply {
        let work = self.lock();
        let chats = work.asked.iter().filter_map(|asked| match &asked.job {
            Job::Chat(chat_id) => Some(ChatToSumUp {
                chat_id: chat_id.clone(),
                asked_at: asked.at,
            }),
            Job::Project(_) => None,
        });
        let failed = work.failed.iter().filter_map(|(job, reason)| match job {
            Job::Chat(chat_id) => Some(FailedSummary {
                chat_id: chat_id.clone(),
                reason: reason.clone(),
            }),
            Job::Project(_) => None,
        });
        SummaryWorkReply {
            chats: chats.collect(),
            failed: failed.collect(),
        }
    }
}

/// Has a chat summed up. A chat that waits for its summary already is not added again.
pub async fn ask(services: &Arc<Services>, chat_id: &str) -> Result<(), ChatError> {
    let settings = settings(services).await?;
    if !settings.is_on {
        return Err(ChatError::SummariesOff);
    }
    services.agent(settings.model.agent).await?;
    let id = chat_id.to_string();
    let read = services
        .readers
        .read(move |reader| reader.summary_input(&id));
    let input = read.await?.ok_or(ChatError::UnknownChat)?;
    if chat_parts(&input.entries, LONGEST_PART).is_empty() {
        return Err(ChatError::NothingSaid);
    }
    add(services, vec![Job::Chat(chat_id.to_string())], None);
    Ok(())
}

/// Call it when a chat has gone to sleep. With the automatic summaries on, a chat with a new turn is summed up. It is
/// tried once for each turn.
pub fn after_sleep(services: &Arc<Services>, chat_id: &str) {
    if services.places.is_closed() {
        return;
    }
    let services = Arc::clone(services);
    let chat_id = chat_id.to_string();
    tokio::spawn(async move {
        match has_new_turn(&services, &chat_id).await {
            Ok(true) => add(
                &services,
                vec![Job::Chat(chat_id)],
                Some(super::Reason::Summaries),
            ),
            Ok(false) => {}
            Err(error) => {
                let log = &services.log;
                log.failure("could not look for a new turn to sum up", &error);
            }
        }
    });
}

async fn has_new_turn(services: &Services, chat_id: &str) -> Result<bool, HelperError> {
    let settings = settings(services).await?;
    if !settings.is_on || !settings.is_automatic {
        return Ok(false);
    }
    let id = chat_id.to_string();
    let readers = &services.readers;
    let turn_id = readers.read(move |reader| reader.turn_to_sum_up(&id));
    let Some(turn_id) = turn_id.await? else {
        return Ok(false);
    };
    let tried = json!({ "auto_summary_turn_id": turn_id });
    let row = patch(Table::Chat, chat_id, tried);
    services.writer.write(vec![row]).await?;
    Ok(true)
}

async fn settings(services: &Services) -> Result<SummarySettings, HelperError> {
    let settings = services.readers.read(|reader| reader.settings()).await?;
    Ok(settings.summaries)
}

/// Adds the jobs in this order. One that waits already is not added again.
fn add(services: &Arc<Services>, jobs: Vec<Job>, reason: Option<super::Reason>) {
    let is_running = {
        let mut work = services.summaries.lock();
        let is_running = !work.asked.is_empty();
        for job in jobs {
            if let Some(asked) = work.asked.iter_mut().find(|asked| asked.job == job) {
                if reason.is_none() {
                    asked.reason = None;
                }
                continue;
            }
            work.failed.remove(&job);
            let at = clock::now_milliseconds();
            work.asked.push_back(Asked { job, at, reason });
        }
        is_running
    };
    services.writer.tell(HelperEvent::SummaryWorkChanged);
    if !is_running {
        tokio::spawn(work_through(Arc::clone(services)));
    }
}

/// Writes the summaries that are asked for until none is left.
async fn work_through(services: Arc<Services>) {
    loop {
        let next = {
            let work = services.summaries.lock();
            work.asked
                .front()
                .map(|asked| (asked.job.clone(), asked.reason))
        };
        let Some((job, reason)) = next else {
            return;
        };
        let result = match &job {
            Job::Chat(chat_id) => sum_up(&services, chat_id, reason).await,
            Job::Project(project_id) => sum_up_project(&services, project_id, reason).await,
        };
        if services.places.is_closed() {
            return;
        }
        let is_last = {
            let mut work = services.summaries.lock();
            if let Err(error) = result {
                if !matches!(
                    error,
                    ChatError::Agent(crate::acp::AgentError::AutomaticStartLimit)
                ) {
                    services.log.trouble("a summary was not written", &error);
                }
                work.failed.insert(job, error.to_string());
            }
            work.asked.pop_front();
            work.asked.is_empty()
        };
        services.writer.tell(HelperEvent::SummaryWorkChanged);
        if is_last {
            return;
        }
    }
}

async fn sum_up(
    services: &Arc<Services>,
    chat_id: &str,
    reason: Option<super::Reason>,
) -> Result<(), ChatError> {
    let settings = settings(services).await?;
    if !settings.is_on {
        return Err(ChatError::SummariesOff);
    }
    let id = chat_id.to_string();
    let read = services
        .readers
        .read(move |reader| reader.summary_input(&id));
    // A chat that was deleted meanwhile needs none.
    let Some(input) = read.await? else {
        return Ok(());
    };
    let parts = chat_parts(&input.entries, LONGEST_PART);
    let place = take_place(services).await?;
    let raw = write_summary(services, &place, &settings.model, &parts, reason).await?;
    drop(place);

    let row = json!({
        "chat_id": chat_id,
        "project_id": input.project_id,
        "agent": settings.model.agent,
        "model": settings.model.model,
        "parts": parts.len(),
        "raw": raw,
        "last_turn_id": input.last_turn_id,
        "written_at": clock::now_milliseconds(),
    });
    let id = random::uuid()?;
    let saved = services
        .writer
        .write(vec![patch(Table::Summary, &id, row)])
        .await;
    if let Err(error) = saved {
        // The database takes no summary of a chat that was deleted while it was written.
        let id = chat_id.to_string();
        let chat = services.readers.read(move |reader| reader.family(&id));
        if !chat.await?.is_empty() {
            return Err(error.into());
        }
    }
    Ok(())
}

async fn write_summary(
    services: &Arc<Services>,
    place: &SidePlace,
    model: &ChosenModel,
    parts: &[String],
    reason: Option<super::Reason>,
) -> Result<String, ChatError> {
    let ask = async |prompt: String| {
        let reply = text_writer::write(services, place, model, &prompt, reason).await?;
        read_reply(&reply).ok_or(ChatError::NoSummary)
    };
    match parts {
        [] => Err(ChatError::NothingSaid),
        [whole] => ask(whole_prompt(whole)).await,
        parts => {
            let mut summaries = Vec::new();
            for (number, part) in (1..).zip(parts) {
                summaries.push(ask(part_prompt(part, number, parts.len())).await?);
            }
            ask(join_prompt(&summaries)).await
        }
    }
}

/// The project's summary, with how many chats have turns that it doesn't cover. With the automatic summaries on, it is made
/// again when a chat has another summary by now. That is tried once for the same summaries.
pub async fn of_project(
    services: &Arc<Services>,
    project_id: &str,
) -> Result<ProjectSummaryReply, HelperError> {
    let id = project_id.to_string();
    let read = services.readers.read(move |reader| {
        Ok((
            reader.project_summary(&id)?,
            reader.project_chats(&id)?,
            reader.settings()?.summaries,
        ))
    });
    let (summary, chats, settings) = read.await?;
    let used: Vec<&str> = summary
        .iter()
        .flat_map(|summary| &summary.chats)
        .map(|chat| chat.summary_id.as_str())
        .collect();
    let is_covered = |chat: &&ProjectChat| {
        let of_chat = chat.summary.as_ref();
        !chat.has_new_turn && of_chat.is_some_and(|summary| used.contains(&summary.id.as_str()))
    };
    let uncovered = chats.iter().filter(|chat| !is_covered(chat)).count();

    let newest: Vec<String> = chats
        .iter()
        .filter_map(|chat| Some(chat.summary.as_ref()?.id.clone()))
        .collect();
    let has_news = newest.iter().any(|id| !used.contains(&id.as_str()));
    if settings.is_on && settings.is_automatic && has_news {
        let is_new_try = {
            let mut work = services.summaries.lock();
            let tried = work.tried.insert(project_id.to_string(), newest.clone());
            tried != Some(newest)
        };
        if is_new_try {
            add(
                services,
                vec![Job::Project(project_id.to_string())],
                Some(super::Reason::Summaries),
            );
        }
    }

    let work = services.summaries.lock();
    let job = Job::Project(project_id.to_string());
    let asked = work.asked.iter().find(|asked| asked.job == job);
    Ok(ProjectSummaryReply {
        summary,
        uncovered_chats: u32::try_from(uncovered).unwrap_or(u32::MAX),
        asked_at: asked.map(|asked| asked.at),
        problem: work.failed.get(&job).cloned(),
    })
}

/// Counts the chats that an update sums up first, and the prompts that it sends for them and for the project.
pub async fn cost_of_update(
    services: &Services,
    project_id: &str,
) -> Result<ProjectUpdateCostReply, HelperError> {
    let id = project_id.to_string();
    let read = services.readers.read(move |reader| {
        let mut cost = ProjectUpdateCostReply { chats: 0, turns: 0 };
        let mut summaries = 0;
        for chat in reader.project_chats(&id)? {
            let mut has_summary = chat.summary.is_some();
            if chat.has_new_turn
                && let Some(input) = reader.summary_input(&chat.id)?
            {
                let parts = chat_parts(&input.entries, LONGEST_PART).len();
                let prompts = if parts > 1 { parts + 1 } else { parts };
                if prompts > 0 {
                    cost.chats += 1;
                    cost.turns += u32::try_from(prompts).unwrap_or(u32::MAX);
                    has_summary = true;
                }
            }
            summaries += u32::from(has_summary);
        }
        // What was done in one chat alone is not shortened.
        cost.turns += u32::from(summaries > 1);
        Ok(cost)
    });
    read.await
}

pub async fn update_project(services: &Arc<Services>, project_id: &str) -> Result<(), ChatError> {
    let settings = settings(services).await?;
    if !settings.is_on {
        return Err(ChatError::SummariesOff);
    }
    services.agent(settings.model.agent).await?;
    let chats = project_chats(services, project_id).await?;
    if chats.is_empty() {
        return Err(ChatError::NothingSaid);
    }
    let new = chats.into_iter().filter(|chat| chat.has_new_turn);
    let mut jobs: Vec<Job> = new.map(|chat| Job::Chat(chat.id)).collect();
    jobs.push(Job::Project(project_id.to_string()));
    add(services, jobs, None);
    Ok(())
}

async fn project_chats(
    services: &Services,
    project_id: &str,
) -> Result<Vec<ProjectChat>, HelperError> {
    let id = project_id.to_string();
    let readers = &services.readers;
    readers.read(move |reader| reader.project_chats(&id)).await
}

/// The title of one of these chats.
pub fn title_of(chats: &[ProjectChat], chat_id: &str) -> String {
    let chat = chats.iter().find(|chat| chat.id == chat_id);
    let title = chat.and_then(|chat| chat.title.clone());
    title.unwrap_or_else(|| "New chat".to_string())
}

/// Makes the summary of a project from those of its chats. It never reads the project's old one.
async fn sum_up_project(
    services: &Arc<Services>,
    project_id: &str,
    reason: Option<super::Reason>,
) -> Result<(), ChatError> {
    // A chat that is deleted meanwhile must not stay in it, so it is then made again without that chat.
    while !make_project_summary(services, project_id, reason).await? {}

    let chats = project_chats(services, project_id).await?;
    let work = services.summaries.lock();
    let failed = chats
        .iter()
        .filter(|chat| chat.has_new_turn)
        .find_map(|chat| Some((chat, work.failed.get(&Job::Chat(chat.id.clone()))?)));
    match failed {
        Some((chat, reason)) => Err(ChatError::ChatNotSummedUp {
            title: title_of(&chats, &chat.id),
            reason: reason.clone(),
        }),
        None => Ok(()),
    }
}

/// Gives false when a chat was deleted before the summary was saved.
async fn make_project_summary(
    services: &Arc<Services>,
    project_id: &str,
    reason: Option<super::Reason>,
) -> Result<bool, ChatError> {
    let settings = settings(services).await?;
    if !settings.is_on {
        return Err(ChatError::SummariesOff);
    }
    let mut writer = settings.model;
    let chats = project_chats(services, project_id).await?;
    let mut done = Vec::new();
    let mut parts = Vec::new();
    for chat in &chats {
        let Some(summary) = &chat.summary else {
            continue;
        };
        let read = sections(&summary.raw);
        if !read.done.is_empty() {
            done.push((title_of(&chats, &chat.id), read.done));
        }
        parts.push(SummedUpChat {
            chat_id: chat.id.clone(),
            summary_id: summary.id.clone(),
            decided: read.decided,
            left: read.left,
        });
    }
    if parts.is_empty() {
        return Err(ChatError::NothingSaid);
    }
    let done = match done.as_slice() {
        [] => String::new(),
        [(_, only)] => {
            // It stays as the model of that chat's summary wrote it.
            let summary = chats.iter().find_map(|chat| chat.summary.as_ref());
            if let Some(summary) = summary.filter(|_| parts.len() == 1) {
                writer = ChosenModel {
                    agent: summary.agent,
                    model: summary.model.clone(),
                };
            }
            only.clone()
        }
        _ => {
            done.reverse();
            shorten(services, &writer, &done, reason).await?
        }
    };
    let summary = ProjectSummary {
        id: random::uuid()?,
        project_id: project_id.to_string(),
        done,
        chats: parts,
        agent: writer.agent,
        model: writer.model,
        written_at: clock::now_milliseconds(),
    };
    Ok(services.writer.save_project_summary(summary).await?)
}

async fn shorten(
    services: &Arc<Services>,
    model: &ChosenModel,
    done: &[(String, String)],
    reason: Option<super::Reason>,
) -> Result<String, ChatError> {
    let place = take_place(services).await?;
    let mut lists = Vec::new();
    for prompt in done_prompts(done, LONGEST_PART) {
        let reply = text_writer::write(services, &place, model, &prompt, reason).await?;
        lists.push(read_done(&reply).ok_or(ChatError::NoSummary)?);
    }
    Ok(lists.join("\n"))
}

/// Waits for a place. An idle chat goes to sleep for it, as for a chat that wakes.
async fn take_place(services: &Services) -> Result<SidePlace, ChatError> {
    let deadline = Instant::now() + PLACE_LIMIT;
    loop {
        let refused = match services.places.take_beside("summary").await {
            Ok(place) => return Ok(place),
            Err(error) => error,
        };
        let is_full = matches!(refused, ChatError::LiveLimit { .. } | ChatError::LowMemory);
        if !is_full || Instant::now() >= deadline {
            return Err(refused);
        }
        tokio::time::sleep(PLACE_PAUSE).await;
    }
}
