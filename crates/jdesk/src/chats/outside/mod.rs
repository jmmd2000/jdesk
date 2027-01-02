//! Chats that were started outside jdesk, such as in a terminal: lists them, reads them, follows them and goes on with one
//! in its own session or in a copy.
//!
//! Only the agents are asked. jdesk opens no file of theirs.

mod background;
mod follow;
mod fork;
mod holder;
mod list;
mod open_check;
mod read;
mod seat;
mod told_options;
mod transcript;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use jdesk_core::outside::is_inside;
use jdesk_core::record::Agent;
use jdesk_store::DataFolder;

use self::seat::Seat;
use super::Services;

pub use self::background::progress;
pub use self::follow::{Following, follow};
pub use self::fork::{fork, go_on};
pub use self::holder::{closable, close};
pub use self::open_check::check_not_open;
pub use self::read::{Found, Opened, add_unread, bring_in, find_news, read};
pub use self::told_options::note_told_options;
pub use self::transcript::Transcript;

/// How old the list may be when a client opens the chat list.
const OLDEST_LIST: Duration = Duration::from_secs(60 * 60);

/// What happens to a list when too little memory is free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Urgency {
    /// It waits.
    Background,
    /// It fails.
    UserWaits,
}

/// Which folders' sessions are listed.
#[derive(Debug, Clone, Default)]
pub struct OutsideFolders {
    /// One whose sessions are left out.
    pub hidden: Option<String>,
    /// The only one whose sessions are listed. `None` for every folder.
    pub only: Option<String>,
}

impl OutsideFolders {
    /// A session in a data folder of any copy of jdesk is one that jdesk opened for itself.
    fn lists(&self, folder: &str) -> bool {
        let is_hidden = self
            .hidden
            .as_ref()
            .is_some_and(|hidden| is_inside(folder, hidden));
        let is_wanted = self
            .only
            .as_ref()
            .is_none_or(|only| is_inside(folder, only));
        is_wanted && !is_hidden && !DataFolder::holds(Path::new(folder))
    }
}

/// What the helper keeps for the chats from outside while it runs.
pub struct Outside {
    folders: OutsideFolders,
    seats: [Arc<Seat>; Agent::ALL.len()],
    /// Those that read what nobody has opened.
    background_seats: [Arc<Seat>; Agent::ALL.len()],
    /// Whether the user wants that.
    reads_older: AtomicBool,
    is_reading: AtomicBool,
    listed_at: Mutex<Option<Instant>>,
    is_listing: AtomicBool,
}

impl Outside {
    pub fn new(folders: OutsideFolders) -> Outside {
        Outside {
            folders,
            seats: Agent::ALL.map(|agent| Arc::new(Seat::new(agent, "outside"))),
            background_seats: Agent::ALL.map(|agent| Arc::new(Seat::new(agent, "older"))),
            reads_older: AtomicBool::new(false),
            is_reading: AtomicBool::new(false),
            listed_at: Mutex::new(None),
            is_listing: AtomicBool::new(false),
        }
    }

    fn seat(&self, agent: Agent) -> &Arc<Seat> {
        &self.seats[place_of(agent)]
    }

    fn background_seat(&self, agent: Agent) -> &Arc<Seat> {
        &self.background_seats[place_of(agent)]
    }

    fn listed_at(&self) -> Option<Instant> {
        *self
            .listed_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the agent gives what is new in a session without opening it.
    pub fn can_read(&self, agent: Agent) -> bool {
        self.seat(agent).can_read()
    }

    fn note_list(&self) {
        *self
            .listed_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    }
}

fn place_of(agent: Agent) -> usize {
    match agent {
        Agent::Claude => 0,
        Agent::Codex => 1,
        Agent::Antigravity => 2,
    }
}

/// Turns the reading of what nobody has opened on or off. It starts at once when there is a list.
pub fn set_reads_older(services: &Arc<Services>, is_on: bool) {
    let outside = &services.outside;
    outside.reads_older.store(is_on, Ordering::Relaxed);
    if outside.listed_at().is_some() {
        background::start(services);
    }
}

/// Lists the sessions in the background when the list is older than an hour, or when there is none since the helper started.
pub fn list_if_old(services: &Arc<Services>) {
    let outside = &services.outside;
    let is_new = outside
        .listed_at()
        .is_some_and(|listed_at| listed_at.elapsed() < OLDEST_LIST);
    if is_new || outside.is_listing.swap(true, Ordering::Relaxed) {
        return;
    }
    let services = Arc::clone(services);
    tokio::spawn(async move {
        list_all(&services, Urgency::Background).await;
        let is_listing = &services.outside.is_listing;
        is_listing.store(false, Ordering::Relaxed);
    });
}

/// Lists the sessions now. Gives the agents that did not answer.
pub async fn refresh(services: &Arc<Services>) -> Vec<Agent> {
    list_all(services, Urgency::UserWaits).await
}

async fn list_all(services: &Arc<Services>, urgency: Urgency) -> Vec<Agent> {
    services.outside.note_list();
    let mut failed = Vec::new();
    for kind in Agent::ALL {
        if services.agent(kind).await.is_err() {
            continue;
        }
        if let Err(error) = list::list(services, kind, urgency).await {
            if matches!(
                error,
                super::error::ChatError::Agent(crate::acp::AgentError::AutomaticStartLimit)
            ) {
                continue;
            }
            failed.push(kind);
            let log = &services.log;
            log.trouble(
                &format!("{} did not list its sessions", kind.title()),
                &error,
            );
        }
    }
    background::start(services);
    failed
}

/// Call it once a second.
pub fn keep_time(services: &Arc<Services>) {
    let outside = &services.outside;
    for seat in outside.seats.iter().chain(&outside.background_seats) {
        seat.leave_when_idle(services);
    }
    // The first list waits for a client that opens the chat list.
    if services.outside.listed_at().is_some() && services.writer.has_clients() {
        list_if_old(services);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_session_that_a_copy_of_jdesk_opened_for_itself_is_not_listed() {
        let parent = tempfile::tempdir().unwrap();
        let other = parent.path().join("elsewhere/boats_dev");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("jdesk.sqlite"), "").unwrap();
        let place = |path: &str| parent.path().join(path).display().to_string();
        let folders = OutsideFolders::default();

        for own in [
            // Its data folder is gone.
            "gone/jdesk_test/empty/offer-claude",
            "share/jdesk/empty/plan-antigravity",
            "elsewhere/boats_dev/empty/offer-codex",
            "elsewhere/boats_dev/artefacts/a",
        ] {
            assert!(!folders.lists(&place(own)), "{own}");
        }
        for outside in [
            "projects/jdesk",
            "projects/jdesk/crates",
            "projects/boats_dev",
            "empty/boats",
        ] {
            assert!(folders.lists(&place(outside)), "{outside}");
        }
    }

    #[test]
    fn the_scratch_folder_is_for_the_development_copy_alone() {
        let scratch = Some("/home/me/scratch".to_string());
        let daily = OutsideFolders {
            hidden: scratch.clone(),
            only: None,
        };
        let development = OutsideFolders {
            hidden: None,
            only: scratch,
        };
        for (folder, is_scratch) in [("/home/me/scratch/a", true), ("/home/me/boats", false)] {
            assert_eq!(development.lists(folder), is_scratch);
            assert_eq!(daily.lists(folder), !is_scratch);
        }
    }
}
