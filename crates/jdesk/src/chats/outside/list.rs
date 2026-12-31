//! Keeps the list of the sessions that each agent has and jdesk did not start.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use jdesk_core::outside::ListedSession;
use jdesk_core::record::{Agent, OutsideSession, Patch, Table};
use jdesk_store::{KnownSessions, LARGEST_WRITE};
use serde_json::json;

use super::super::error::ChatError;
use super::super::{Services, patch};
use super::seat::{Lease, Urgency};
use crate::acp::{Pages, refused};
use crate::error::HelperError;
use crate::projects;
use crate::random;

const METHOD_NOT_FOUND: i32 = -32601;

/// Asks the agent for its sessions and saves what is new. An agent that can't list them has none.
pub async fn list(services: &Services, kind: Agent, urgency: Urgency) -> Result<(), ChatError> {
    let seat = services.outside.seat(kind);
    let lease = match urgency {
        Urgency::Background => seat.wait(services).await?,
        Urgency::UserWaits => seat.take(services, urgency).await?,
    };
    let mut lease = lease.ok_or(ChatError::Stopping)?;
    let listed = ask(&mut lease).await?;
    // It holds the agent until the list is saved, so that a session that is read meanwhile is not set back.
    save(services, kind, listed).await?;
    // The next agent may need its place.
    lease.leave().await?;
    Ok(())
}

/// Every session that the agent lists.
pub async fn ask(lease: &mut Lease) -> Result<Vec<ListedSession>, ChatError> {
    let agent = lease.agent.clone();
    let mut pages = Pages::new("sessions");
    while let Some(params) = pages.next() {
        match lease.ask("session/list", params).await?.reply {
            Ok(page) => pages.take(&page),
            Err(error) if i32::from(error.code) == METHOD_NOT_FOUND => break,
            Err(error) => {
                return Err(refused(agent.as_ref(), "to list its sessions")(error).into());
            }
        }
    }
    let items = pages.items();
    Ok(items.iter().filter_map(ListedSession::read).collect())
}

async fn save(
    services: &Services,
    kind: Agent,
    listed: Vec<ListedSession>,
) -> Result<(), HelperError> {
    let read = services
        .readers
        .read(move |reader| Ok((reader.outside_sessions(kind)?, reader.known_sessions(kind)?)));
    let (stored, known) = read.await?;
    let mut stored: BTreeMap<String, OutsideSession> = stored
        .into_iter()
        .map(|session| (session.session_id.clone(), session))
        .collect();

    let mut patches = Vec::new();
    let mut projects = HashMap::new();
    for session in listed {
        if !is_outside(services, &session, &known) {
            continue;
        }
        let old = stored.remove(&session.session_id);
        if old.as_ref().is_some_and(|old| is_same(old, &session)) {
            continue;
        }
        let project_id = match projects.get(&session.folder) {
            Some(project_id) => Option::clone(project_id),
            None => {
                let project_id = project_of(services, &session.folder).await?;
                projects.insert(session.folder.clone(), project_id.clone());
                project_id
            }
        };
        let id = match old {
            Some(old) => old.id,
            None => random::uuid()?,
        };
        let fields = json!({
            "agent": kind,
            "session_id": session.session_id,
            "project_id": project_id,
            "folder": session.folder,
            "title": session.title,
            "updated_at": session.updated_at,
            "hidden": false,
        });
        patches.push(patch(Table::OutsideSession, &id, fields));
    }
    // The agent no longer has the rest. A chat that one of them became stays.
    let gone = stored
        .into_values()
        .filter(|session| !session.hidden && session.chat_id.is_none());
    patches.extend(gone.map(|session| hide(&session)));
    for patches in patches.chunks(LARGEST_WRITE) {
        services.writer.write(patches.to_vec()).await?;
    }
    Ok(())
}

pub fn hide(session: &OutsideSession) -> Patch {
    let fields = json!({ "hidden": true });
    patch(Table::OutsideSession, &session.id, fields)
}

fn is_outside(services: &Services, session: &ListedSession, known: &KnownSessions) -> bool {
    !known.own.contains(&session.session_id)
        && !known.deleted.contains(&session.session_id)
        && services.outside.folders.lists(&session.folder)
}

fn is_same(old: &OutsideSession, new: &ListedSession) -> bool {
    !old.hidden
        && old.folder == new.folder
        && old.title == new.title
        && old.updated_at == new.updated_at
}

async fn project_of(services: &Services, folder: &str) -> Result<Option<String>, HelperError> {
    match projects::repo_of(Path::new(folder)).await {
        Some(repo) => Ok(Some(services.writer.project_of(repo).await?)),
        None => Ok(None),
    }
}
