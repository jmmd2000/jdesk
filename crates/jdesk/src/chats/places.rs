//! Which chats are awake, and which one sleeps when another needs its place.
//!
//! A chat that starts subagents in other agents shares its place with one of them at a time, because it does little but
//! wait for them. So one of them can always run, however many chats wait for theirs, and the limit can't block them for
//! good. At worst, twice as many agents run as there are places.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use jdesk_core::chat::Report;
use tokio::sync::Notify;

use super::error::ChatError;

/// What one chat takes with its agent and the servers the agent starts.
const CHAT_BYTES: u64 = 300 * 1024 * 1024;
/// What stays free for everything else.
const RESERVE_BYTES: u64 = 1024 * 1024 * 1024;
/// How long an agent that was started ahead of a prompt waits for it.
const AHEAD_LIMIT: Duration = Duration::from_secs(2 * 60);

/// Counts the chats that are awake. A chat takes a place before it wakes, and gives it back when it is asleep.
pub struct Places {
    limit: AtomicUsize,
    awake: Mutex<HashMap<String, Awake>>,
    /// Set when the helper stops.
    is_closed: AtomicBool,
    /// Told of every change that may free a place.
    changed: Notify,
    /// Puts a chat to sleep, if it is still idle when it hears of it. Gives false when the chat can't hear it now.
    ask_to_sleep: Box<dyn Fn(&str) -> bool + Send + Sync>,
    /// The memory that is free now, in bytes.
    free_memory: fn() -> Option<u64>,
}

struct Awake {
    is_working: bool,
    is_waiting: bool,
    used_at: Instant,
    is_asked_to_sleep: bool,
    /// It is work beside the chats, which ends by itself.
    is_beside: bool,
    sleeps_once_idle: bool,
    /// Its agent was started while the user types, and has had no work since.
    is_ahead: bool,
    /// The chat that started this one, for a subagent that works for it.
    parent: Option<String>,
}

impl Awake {
    fn new(parent: Option<&str>) -> Awake {
        Awake {
            is_working: true,
            is_waiting: false,
            used_at: Instant::now(),
            is_asked_to_sleep: false,
            is_beside: false,
            sleeps_once_idle: false,
            is_ahead: false,
            parent: parent.map(str::to_string),
        }
    }
}

/// How many places are taken. A chat and one of its subagents that work take one together.
fn count_taken(awake: &HashMap<String, Awake>) -> usize {
    let working = awake.values().filter(|chat| chat.is_working);
    let sharing: HashSet<&String> = working
        .filter_map(|chat| chat.parent.as_ref())
        .filter(|parent| awake.contains_key(*parent))
        .collect();
    awake.len() - sharing.len()
}

/// Whether a new subagent of `parent` can share the place of that chat.
fn can_share(awake: &HashMap<String, Awake>, parent: &str) -> bool {
    let has_other = |chat: &Awake| chat.is_working && chat.parent.as_deref() == Some(parent);
    awake.contains_key(parent) && !awake.values().any(has_other)
}

enum Outcome {
    Taken,
    /// A chat is on its way to sleep.
    Wait,
    Refused(ChatError),
}

/// One chat that is awake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AwakeChat {
    pub id: String,
    pub is_working: bool,
}

/// A place that is taken by no chat.
pub struct SidePlace {
    places: Arc<Places>,
    pub name: String,
}

impl Drop for SidePlace {
    fn drop(&mut self) {
        self.places.give_back(&self.name);
    }
}

impl Places {
    pub fn new(
        limit: usize,
        ask_to_sleep: Box<dyn Fn(&str) -> bool + Send + Sync>,
        free_memory: fn() -> Option<u64>,
    ) -> Places {
        Places {
            limit: AtomicUsize::new(limit),
            awake: Mutex::new(HashMap::new()),
            is_closed: AtomicBool::new(false),
            changed: Notify::new(),
            ask_to_sleep,
            free_memory,
        }
    }

    /// Sets how many chats may be awake. With a lower limit, none that is awake has to sleep before another needs a place.
    pub fn set_limit(&self, limit: usize) {
        self.limit.store(limit, Ordering::Relaxed);
        self.changed.notify_waiters();
    }

    fn limit(&self) -> usize {
        self.limit.load(Ordering::Relaxed)
    }

    /// Takes a place for the chat. With none free, the idle chat that was used least recently goes to sleep first.
    pub async fn take(&self, chat_id: &str) -> Result<(), ChatError> {
        loop {
            // Made before the look, so that a change just after it is not missed.
            let changed = self.changed.notified();
            match self.try_take(chat_id, None) {
                Outcome::Taken => return Ok(()),
                Outcome::Refused(error) => return Err(error),
                Outcome::Wait => changed.await,
            }
        }
    }

    /// Takes a place for a subagent of another chat. With none free it waits for one, however long that takes.
    pub async fn take_for_child(&self, chat_id: &str, parent: &str) -> Result<(), ChatError> {
        loop {
            let changed = self.changed.notified();
            match self.try_take(chat_id, Some(parent)) {
                Outcome::Taken => return Ok(()),
                Outcome::Wait | Outcome::Refused(ChatError::LiveLimit { .. }) => changed.await,
                Outcome::Refused(error) => return Err(error),
            }
        }
    }

    /// Takes a place for work beside the chats, if one is free. No chat goes to sleep for it. The place is given back
    /// when the result is dropped, and a chat that needs it meanwhile waits for that.
    pub fn take_free(self: &Arc<Self>, name: &str) -> Option<SidePlace> {
        if self.is_closed() {
            return None;
        }
        let mut awake = self.lock();
        if awake.contains_key(name) || !self.has_room(&awake) {
            return None;
        }
        let place = Awake {
            // It ends soon, as a chat does that is on its way to sleep.
            is_asked_to_sleep: true,
            is_beside: true,
            ..Awake::new(None)
        };
        awake.insert(name.to_string(), place);
        Some(SidePlace {
            places: Arc::clone(self),
            name: name.to_string(),
        })
    }

    /// Takes a place for work beside the chats, as `take` does for a chat. The place is given back when the result is
    /// dropped.
    pub async fn take_beside(self: &Arc<Self>, name: &str) -> Result<SidePlace, ChatError> {
        self.take(name).await?;
        if let Some(place) = self.lock().get_mut(name) {
            place.is_beside = true;
        }
        Ok(SidePlace {
            places: Arc::clone(self),
            name: name.to_string(),
        })
    }

    fn has_room(&self, awake: &HashMap<String, Awake>) -> bool {
        count_taken(awake) < self.limit() && self.has_memory()
    }

    /// Whether another agent can start as far as memory goes. Without a figure the limit alone decides.
    pub fn has_memory(&self) -> bool {
        (self.free_memory)().is_none_or(|free| free >= CHAT_BYTES + RESERVE_BYTES)
    }

    fn try_take(&self, chat_id: &str, parent: Option<&str>) -> Outcome {
        if self.is_closed() {
            return Outcome::Refused(ChatError::Stopping);
        }
        let mut awake = self.lock();
        if awake.contains_key(chat_id) {
            return Outcome::Taken;
        }
        let has_place = count_taken(&awake) < self.limit()
            || parent.is_some_and(|parent| can_share(&awake, parent));
        if has_place && self.has_memory() {
            awake.insert(chat_id.to_string(), Awake::new(parent));
            return Outcome::Taken;
        }

        if awake.values().any(|chat| chat.is_asked_to_sleep) {
            return Outcome::Wait;
        }
        let longest_idle = awake
            .iter_mut()
            // A subagent shares the place of its parent sooner or later, so it leaves that one awake.
            .filter(|(id, chat)| !chat.is_working && Some(id.as_str()) != parent)
            .min_by_key(|(_, chat)| chat.used_at);
        if let Some((id, chat)) = longest_idle
            && (self.ask_to_sleep)(id)
        {
            chat.is_asked_to_sleep = true;
            return Outcome::Wait;
        }
        if awake.values().any(|place| place.is_beside) {
            return Outcome::Wait;
        }
        if has_place {
            return Outcome::Refused(ChatError::LowMemory);
        }
        Outcome::Refused(ChatError::LiveLimit {
            limit: self.limit(),
        })
    }

    /// Refuses every start from now on, also one that waits for a place.
    pub fn close(&self) {
        self.is_closed.store(true, Ordering::Relaxed);
        self.changed.notify_waiters();
    }

    /// Whether the helper stops. A chat may have taken its place just before that, so it asks again before its agent
    /// starts.
    pub fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::Relaxed)
    }

    /// Takes note of what a chat does now.
    pub fn report(&self, chat_id: &str, report: Report) {
        if report.is_asleep {
            self.give_back(chat_id);
            return;
        }
        self.stays_awake(chat_id, report.is_working, report.is_waiting);
        self.ask_if_wanted(chat_id);
    }

    /// Puts the chat to sleep as soon as it has nothing to do.
    pub fn sleep_once_idle(&self, chat_id: &str) {
        if let Some(chat) = self.lock().get_mut(chat_id) {
            chat.sleeps_once_idle = true;
        }
        self.ask_if_wanted(chat_id);
    }

    fn ask_if_wanted(&self, chat_id: &str) {
        if let Some(chat) = self.lock().get_mut(chat_id)
            && chat.sleeps_once_idle
            && !chat.is_working
            && !chat.is_asked_to_sleep
        {
            chat.is_asked_to_sleep = (self.ask_to_sleep)(chat_id);
        }
    }

    /// The chat was asked to sleep and has something to do after all.
    pub fn refuses_to_sleep(&self, chat_id: &str, is_working: bool) {
        self.stays_awake(chat_id, is_working, false);
    }

    fn stays_awake(&self, chat_id: &str, is_working: bool, is_waiting: bool) {
        if let Some(chat) = self.lock().get_mut(chat_id) {
            chat.is_working = is_working;
            chat.is_waiting = is_waiting;
            chat.is_ahead &= !is_working;
            chat.used_at = Instant::now();
            chat.is_asked_to_sleep = false;
        }
        self.changed.notify_waiters();
    }

    /// Has a chat that was started ahead of a prompt sleep soon when none comes.
    pub fn note_ahead(&self, chat_id: &str) {
        if let Some(chat) = self.lock().get_mut(chat_id) {
            chat.is_ahead = true;
        }
    }

    /// Keeps an awake chat awake for longer while the user types.
    pub fn note_typing(&self, chat_id: &str) -> bool {
        let mut awake = self.lock();
        let Some(chat) = awake.get_mut(chat_id) else {
            return false;
        };
        chat.used_at = Instant::now();
        true
    }

    pub fn is_awake(&self, chat_id: &str) -> bool {
        self.lock().contains_key(chat_id)
    }

    pub fn give_back(&self, chat_id: &str) {
        self.lock().remove(chat_id);
        self.changed.notify_waiters();
    }

    /// Puts each chat to sleep that has been idle for `limit`.
    pub fn sleep_idle(&self, limit: Duration) {
        for (id, chat) in self.lock().iter_mut() {
            let is_due = !chat.is_working && !chat.is_asked_to_sleep;
            let limit = if chat.is_ahead {
                limit.min(AHEAD_LIMIT)
            } else {
                limit
            };
            if is_due && chat.used_at.elapsed() >= limit {
                chat.is_asked_to_sleep = (self.ask_to_sleep)(id);
            }
        }
    }

    pub async fn wait_until_all_sleep(&self) {
        loop {
            let changed = self.changed.notified();
            if self.lock().is_empty() {
                return;
            }
            changed.await;
        }
    }

    pub fn awake(&self) -> Vec<AwakeChat> {
        let mut chats: Vec<AwakeChat> = self
            .lock()
            .iter()
            .map(|(id, chat)| AwakeChat {
                id: id.clone(),
                is_working: chat.is_working,
            })
            .collect();
        chats.sort_by(|one, other| one.id.cmp(&other.id));
        chats
    }

    /// Whether a chat gets on with something now. One that waits for the user doesn't count, and neither does the chat that
    /// started it as a subagent or an agent beside the chats.
    pub fn is_chat_working(&self) -> bool {
        let awake = self.lock();
        let waiting = awake.values().filter(|chat| chat.is_waiting);
        let held_up: HashSet<&String> = waiting.filter_map(|chat| chat.parent.as_ref()).collect();
        awake.iter().any(|(id, chat)| {
            let gets_on = chat.is_working && !chat.is_waiting && !chat.is_beside;
            gets_on && !held_up.contains(id)
        })
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Awake>> {
        self.awake.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The memory that a new process could have, in bytes. `None` when Linux gives no figure.
pub fn free_memory() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let kilobytes: u64 = line.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(kilobytes * 1024)
}

#[cfg(test)]
mod tests {
    use jdesk_core::record::ChatStatus;

    use super::*;

    const PLENTY: fn() -> Option<u64> = || Some(CHAT_BYTES + RESERVE_BYTES);
    const LITTLE: fn() -> Option<u64> = || Some(CHAT_BYTES + RESERVE_BYTES - 1);

    fn report(is_asleep: bool, is_working: bool) -> Report {
        Report {
            is_asleep,
            is_working,
            is_waiting: false,
            status: ChatStatus::Idle,
            queue_held: None,
        }
    }

    /// Places for two chats, with the IDs of the chats that were asked to sleep.
    fn places(free_memory: fn() -> Option<u64>) -> (Places, Arc<Mutex<Vec<String>>>) {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let note = Arc::clone(&asked);
        let ask = move |id: &str| {
            note.lock().unwrap().push(id.to_string());
            true
        };
        (Places::new(2, Box::new(ask), free_memory), asked)
    }

    fn is_awake(places: &Places, id: &str) -> bool {
        places.awake().iter().any(|chat| chat.id == id)
    }

    #[tokio::test]
    async fn a_new_chat_waits_for_the_one_used_least_recently_to_sleep() {
        let (places, asked) = places(PLENTY);
        places.take("old").await.unwrap();
        places.take("new").await.unwrap();
        places.report("new", report(false, false));
        std::thread::sleep(Duration::from_millis(2));
        places.report("old", report(false, false));

        let third = places.take("third");
        let sleep = async {
            tokio::task::yield_now().await;
            assert_eq!(*asked.lock().unwrap(), ["new"]);
            assert!(!is_awake(&places, "third"));
            places.report("new", report(true, false));
        };
        let (taken, ()) = tokio::join!(third, sleep);
        taken.unwrap();
        assert!(is_awake(&places, "third") && is_awake(&places, "old"));
    }

    #[tokio::test]
    async fn a_chat_that_has_work_again_keeps_its_place() {
        let (places, asked) = places(PLENTY);
        places.take("one").await.unwrap();
        places.take("two").await.unwrap();
        assert!(matches!(
            places.take("three").await,
            Err(ChatError::LiveLimit { limit: 2 })
        ));

        places.report("one", report(false, false));
        let third = places.take("three");
        let refuse = async {
            tokio::task::yield_now().await;
            places.refuses_to_sleep("one", true);
        };
        let (taken, ()) = tokio::join!(third, refuse);
        assert!(matches!(taken, Err(ChatError::LiveLimit { .. })));
        assert_eq!(*asked.lock().unwrap(), ["one"]);
        // A chat that has a place needs no second one.
        places.take("one").await.unwrap();
    }

    #[tokio::test]
    async fn a_start_that_waits_for_a_place_is_refused_when_the_helper_stops() {
        let (places, _) = places(PLENTY);
        places.take("one").await.unwrap();
        places.take("two").await.unwrap();
        places.report("one", report(false, false));
        let third = places.take("three");
        let stop = async {
            tokio::task::yield_now().await;
            places.close();
        };
        let (taken, ()) = tokio::join!(third, stop);
        assert!(matches!(taken, Err(ChatError::Stopping)));
        assert!(matches!(places.take("two").await, Err(ChatError::Stopping)));
    }

    /// Whether the future is done after it had its chance.
    async fn is_done<Done>(future: &mut (impl Future<Output = Done> + Unpin)) -> bool {
        tokio::time::timeout(Duration::from_millis(20), future)
            .await
            .is_ok()
    }

    #[tokio::test]
    async fn chats_that_all_wait_for_subagents_never_block_them() {
        let (places, _) = places(PLENTY);
        places.take("one").await.unwrap();
        places.take("two").await.unwrap();
        // Every place is taken by a chat that waits, and each still gets its first subagent.
        places.take_for_child("one-a", "one").await.unwrap();
        places.take_for_child("two-a", "two").await.unwrap();

        let mut second = Box::pin(places.take_for_child("one-b", "one"));
        assert!(!is_done(&mut second).await);
        assert!(matches!(
            places.take("three").await,
            Err(ChatError::LiveLimit { limit: 2 })
        ));
        // That of another chat leaves nothing to share.
        places.report("two-a", report(true, false));
        assert!(!is_done(&mut second).await);
        places.report("one-a", report(true, false));
        assert!(is_done(&mut second).await);
    }

    #[tokio::test]
    async fn a_subagent_that_waits_gets_a_place_that_a_chat_gives_back() {
        let (places, _) = places(PLENTY);
        places.take("one").await.unwrap();
        places.take("two").await.unwrap();
        places.take_for_child("one-a", "one").await.unwrap();
        let mut second = Box::pin(places.take_for_child("one-b", "one"));
        assert!(!is_done(&mut second).await);
        places.report("two", report(true, false));
        assert!(is_done(&mut second).await);
    }

    #[tokio::test]
    async fn a_subagent_counts_as_work_until_it_waits_for_the_user() {
        let (places, _) = places(PLENTY);
        places.take("one").await.unwrap();
        places.take_for_child("one-a", "one").await.unwrap();
        assert!(places.is_chat_working());
        let working = places.awake().into_iter().filter(|chat| chat.is_working);
        assert_eq!(working.count(), 2);

        // The chat that started it can only wait with it.
        let waits = Report {
            is_waiting: true,
            ..report(false, true)
        };
        places.report("one-a", waits);
        assert!(!places.is_chat_working());
        places.take_for_child("one-b", "one").await.unwrap();
        assert!(places.is_chat_working());
    }

    #[tokio::test]
    async fn a_chat_that_is_done_sleeps_once_its_work_ends() {
        let (places, asked) = places(PLENTY);
        places.take("one").await.unwrap();
        places.sleep_once_idle("one");
        assert!(asked.lock().unwrap().is_empty());
        places.report("one", report(false, false));
        assert_eq!(*asked.lock().unwrap(), ["one"]);
    }

    #[tokio::test]
    async fn a_chat_that_was_started_ahead_sleeps_before_the_others_until_it_works() {
        let (places, asked) = places(PLENTY);
        for id in ["one", "ahead"] {
            places.take(id).await.unwrap();
            places.report(id, report(false, false));
        }
        places.note_ahead("ahead");
        let since = Instant::now().checked_sub(AHEAD_LIMIT).unwrap();
        for chat in places.lock().values_mut() {
            chat.used_at = since;
        }
        places.sleep_idle(2 * AHEAD_LIMIT);
        assert_eq!(*asked.lock().unwrap(), ["ahead"]);

        places.report("ahead", report(false, true));
        places.report("ahead", report(false, false));
        places.lock().get_mut("ahead").unwrap().used_at = since;
        places.sleep_idle(2 * AHEAD_LIMIT);
        assert_eq!(asked.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn too_little_memory_refuses_a_start_with_places_free() {
        let (places, _) = places(LITTLE);
        assert!(matches!(
            places.take("one").await,
            Err(ChatError::LowMemory)
        ));
        assert!(places.awake().is_empty());
    }

    #[tokio::test]
    async fn a_chat_that_waits_for_an_answer_gets_on_with_nothing() {
        let (places, _) = places(|| None);
        places.take("one").await.unwrap();
        assert!(places.is_chat_working());
        let waiting = Report {
            is_waiting: true,
            ..report(false, true)
        };
        places.report("one", waiting);
        assert!(!places.is_chat_working());
        assert!(places.awake()[0].is_working);
    }
}
