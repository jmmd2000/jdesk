//! Which chats are awake, and which one sleeps when another needs its place.

use std::collections::HashMap;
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

/// Counts the chats that are awake. A chat takes a place before it wakes, and gives it back when it is asleep.
pub struct Places {
    limit: usize,
    awake: Mutex<HashMap<String, Awake>>,
    /// Set when the helper stops.
    is_closed: AtomicBool,
    /// How many chats wait for a place.
    waiting: AtomicUsize,
    /// Told of every change that may free a place.
    changed: Notify,
    /// Puts a chat to sleep, if it is still idle when it hears of it. Gives false when the chat can't hear it now.
    ask_to_sleep: Box<dyn Fn(&str) -> bool + Send + Sync>,
    /// The memory that is free now, in bytes.
    free_memory: fn() -> Option<u64>,
}

struct Awake {
    is_working: bool,
    used_at: Instant,
    is_asked_to_sleep: bool,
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

/// Counts as one chat that waits, until it is dropped.
struct Waiting<'a>(&'a AtomicUsize);

impl Waiting<'_> {
    fn new(count: &AtomicUsize) -> Waiting<'_> {
        count.fetch_add(1, Ordering::Relaxed);
        Waiting(count)
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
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
            limit,
            awake: Mutex::new(HashMap::new()),
            is_closed: AtomicBool::new(false),
            waiting: AtomicUsize::new(0),
            changed: Notify::new(),
            ask_to_sleep,
            free_memory,
        }
    }

    /// Takes a place for the chat. With none free, the idle chat that was used least recently goes to sleep first.
    pub async fn take(&self, chat_id: &str) -> Result<(), ChatError> {
        loop {
            // Made before the look, so that a change just after it is not missed.
            let changed = self.changed.notified();
            match self.try_take(chat_id) {
                Outcome::Taken => return Ok(()),
                Outcome::Refused(error) => return Err(error),
                Outcome::Wait => {
                    let _waiting = Waiting::new(&self.waiting);
                    changed.await;
                }
            }
        }
    }

    /// Takes a place for each of the chats, or for none of them.
    pub async fn take_all(&self, chat_ids: &[String]) -> Result<(), ChatError> {
        self.check_room_for(chat_ids.len())?;
        for (count, id) in chat_ids.iter().enumerate() {
            if let Err(error) = self.take(id).await {
                for taken in &chat_ids[..count] {
                    self.give_back(taken);
                }
                return Err(error);
            }
        }
        Ok(())
    }

    /// Fails when there is too little room even with every idle chat asleep. No chat goes to sleep for that.
    fn check_room_for(&self, count: usize) -> Result<(), ChatError> {
        let awake = self.lock();
        // What was asked to sleep, and work beside the chats, gives its place back soon.
        let working = awake
            .values()
            .filter(|chat| chat.is_working && !chat.is_asked_to_sleep)
            .count();
        if working + count > self.limit {
            return Err(ChatError::NoRoomForGroup {
                count,
                working,
                limit: self.limit,
            });
        }
        // An agent takes its memory only some time after its chat has a place, so the chats are counted together here.
        let freed_by_sleep = (awake.len() - working) as u64 * CHAT_BYTES;
        let needed = count as u64 * CHAT_BYTES + RESERVE_BYTES;
        match (self.free_memory)() {
            Some(free) if free + freed_by_sleep < needed => Err(ChatError::LowMemory),
            _ => Ok(()),
        }
    }

    /// Takes a place for work beside the chats, if one is free. No chat goes to sleep for it. The place is given back
    /// when the result is dropped, and a chat that needs it meanwhile waits for that.
    pub fn take_free(self: &Arc<Self>, name: &str) -> Option<SidePlace> {
        if self.is_closed() || self.is_wanted() {
            return None;
        }
        let mut awake = self.lock();
        if awake.contains_key(name) || !self.has_room(&awake) {
            return None;
        }
        let place = Awake {
            is_working: true,
            used_at: Instant::now(),
            // It ends by itself soon, as a chat does that is on its way to sleep.
            is_asked_to_sleep: true,
        };
        awake.insert(name.to_string(), place);
        Some(SidePlace {
            places: Arc::clone(self),
            name: name.to_string(),
        })
    }

    /// Takes a place for work beside the chats that the user waits for. An idle chat goes to sleep for it.
    pub async fn take_beside(self: &Arc<Self>, name: &str) -> Result<SidePlace, ChatError> {
        self.take(name).await?;
        if let Some(place) = self.lock().get_mut(name) {
            place.is_asked_to_sleep = true;
        }
        Ok(SidePlace {
            places: Arc::clone(self),
            name: name.to_string(),
        })
    }

    /// Whether a chat waits for a place. Work beside the chats that goes on for long gives its own back then.
    pub fn is_wanted(&self) -> bool {
        self.waiting.load(Ordering::Relaxed) > 0
    }

    fn has_room(&self, awake: &HashMap<String, Awake>) -> bool {
        awake.len() < self.limit && self.has_memory()
    }

    /// Without a figure the limit alone decides.
    fn has_memory(&self) -> bool {
        (self.free_memory)().is_none_or(|free| free >= CHAT_BYTES + RESERVE_BYTES)
    }

    fn try_take(&self, chat_id: &str) -> Outcome {
        if self.is_closed() {
            return Outcome::Refused(ChatError::Stopping);
        }
        let mut awake = self.lock();
        if awake.contains_key(chat_id) {
            return Outcome::Taken;
        }
        let has_place = awake.len() < self.limit;
        if has_place && self.has_memory() {
            let place = Awake {
                is_working: true,
                used_at: Instant::now(),
                is_asked_to_sleep: false,
            };
            awake.insert(chat_id.to_string(), place);
            return Outcome::Taken;
        }

        if awake.values().any(|chat| chat.is_asked_to_sleep) {
            return Outcome::Wait;
        }
        let longest_idle = awake
            .iter_mut()
            .filter(|(_, chat)| !chat.is_working)
            .min_by_key(|(_, chat)| chat.used_at);
        if let Some((id, chat)) = longest_idle
            && (self.ask_to_sleep)(id)
        {
            chat.is_asked_to_sleep = true;
            return Outcome::Wait;
        }
        if has_place {
            return Outcome::Refused(ChatError::LowMemory);
        }
        Outcome::Refused(ChatError::LiveLimit { limit: self.limit })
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
        self.stays_awake(chat_id, report.is_working);
    }

    /// The chat was asked to sleep and has something to do after all.
    pub fn refuses_to_sleep(&self, chat_id: &str, is_working: bool) {
        self.stays_awake(chat_id, is_working);
    }

    fn stays_awake(&self, chat_id: &str, is_working: bool) {
        if let Some(chat) = self.lock().get_mut(chat_id) {
            chat.is_working = is_working;
            chat.used_at = Instant::now();
            chat.is_asked_to_sleep = false;
        }
        self.changed.notify_waiters();
    }

    pub fn give_back(&self, chat_id: &str) {
        self.lock().remove(chat_id);
        self.changed.notify_waiters();
    }

    /// Puts each chat to sleep that has been idle for `limit`.
    pub fn sleep_idle(&self, limit: Duration) {
        for (id, chat) in self.lock().iter_mut() {
            let is_due = !chat.is_working && !chat.is_asked_to_sleep;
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

    #[tokio::test]
    async fn a_group_gets_a_place_for_each_chat_or_none() {
        let ids = ["a".to_string(), "b".to_string()];
        let (places, asked) = places(|| Some(2 * CHAT_BYTES + RESERVE_BYTES));
        places.take("one").await.unwrap();
        assert!(matches!(
            places.take_all(&ids).await,
            Err(ChatError::NoRoomForGroup {
                count: 2,
                working: 1,
                limit: 2
            })
        ));
        places.report("one", report(false, false));
        assert!(asked.lock().unwrap().is_empty() && is_awake(&places, "one"));

        // An idle chat makes room.
        let sleep = async {
            tokio::task::yield_now().await;
            assert_eq!(*asked.lock().unwrap(), ["one"]);
            places.report("one", report(true, false));
        };
        let (taken, ()) = tokio::join!(places.take_all(&ids), sleep);
        taken.unwrap();
        assert!(is_awake(&places, "a") && is_awake(&places, "b"));

        // There is memory for one of the two.
        let (places, _) = self::places(PLENTY);
        assert!(matches!(
            places.take_all(&ids).await,
            Err(ChatError::LowMemory)
        ));
        assert_eq!(places.awake(), []);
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
}
