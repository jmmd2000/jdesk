//! Has chats summed up, one after the other, on a task of its own.
//!
//! A summary is made from the chat's record, so the chat itself is left alone and need not be awake.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jdesk_core::api::{ChatToSumUp, FailedSummary, HelperEvent, SummaryWorkReply};
use jdesk_core::record::Table;
use jdesk_core::settings::{ChosenModel, SummarySettings};
use jdesk_core::summary::{
    LONGEST_PART, chat_parts, join_prompt, part_prompt, read_reply, whole_prompt,
};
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
    asked: VecDeque<ChatToSumUp>,
    /// Why the last summary of a chat was not written.
    failed: BTreeMap<String, String>,
}

impl Summaries {
    fn lock(&self) -> MutexGuard<'_, Work> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn work(&self) -> SummaryWorkReply {
        let work = self.lock();
        let failed = |(chat_id, reason): (&String, &String)| FailedSummary {
            chat_id: chat_id.clone(),
            reason: reason.clone(),
        };
        SummaryWorkReply {
            chats: work.asked.iter().cloned().collect(),
            failed: work.failed.iter().map(failed).collect(),
        }
    }
}

/// Has a chat summed up. A chat that waits for its summary already is not added again.
pub async fn ask(services: &Arc<Services>, chat_id: &str) -> Result<(), ChatError> {
    let settings = settings(services).await?;
    if !settings.is_on {
        return Err(ChatError::SummariesOff);
    }
    services.agent(settings.model.agent)?;
    let id = chat_id.to_string();
    let read = services
        .readers
        .read(move |reader| reader.summary_input(&id));
    let input = read.await?.ok_or(ChatError::UnknownChat)?;
    if chat_parts(&input.entries, LONGEST_PART).is_empty() {
        return Err(ChatError::NothingSaid);
    }
    add(services, chat_id);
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
            Ok(true) => add(&services, &chat_id),
            Ok(false) => {}
            Err(error) => {
                let log = &services.log;
                log.error(&format!("could not look for a new turn to sum up: {error}"));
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

fn add(services: &Arc<Services>, chat_id: &str) {
    let is_first = {
        let mut work = services.summaries.lock();
        if work.asked.iter().any(|asked| asked.chat_id == chat_id) {
            return;
        }
        work.failed.remove(chat_id);
        work.asked.push_back(ChatToSumUp {
            chat_id: chat_id.to_string(),
            asked_at: clock::now_milliseconds(),
        });
        work.asked.len() == 1
    };
    services.writer.tell(HelperEvent::SummaryWorkChanged);
    if is_first {
        tokio::spawn(work_through(Arc::clone(services)));
    }
}

/// Writes the summaries that are asked for until none is left.
async fn work_through(services: Arc<Services>) {
    loop {
        let next = services.summaries.lock().asked.front().cloned();
        let Some(ChatToSumUp { chat_id, .. }) = next else {
            return;
        };
        let result = sum_up(&services, &chat_id).await;
        if services.places.is_closed() {
            return;
        }
        let is_last = {
            let mut work = services.summaries.lock();
            if let Err(error) = result {
                let log = &services.log;
                log.warn(&format!("a summary was not written: {error}"));
                work.failed.insert(chat_id, error.to_string());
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

async fn sum_up(services: &Arc<Services>, chat_id: &str) -> Result<(), ChatError> {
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
    let raw = write_summary(services, &place, &settings.model, &parts).await?;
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
) -> Result<String, ChatError> {
    let ask = async |prompt: String| {
        let reply = text_writer::write(services, place, model, &prompt).await?;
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
