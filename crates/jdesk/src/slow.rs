//! Tells the log which requests took long, and what they waited for.

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::log::Log;
use crate::status::format_bytes;

/// A request that takes longer than this is logged.
const SLOW: Duration = Duration::from_millis(500);

tokio::task_local! {
    static WAITS: Arc<Waits>;
}

/// How long the request that runs has waited, in microseconds.
#[derive(Default)]
pub struct Waits {
    reader: AtomicU64,
    writer: AtomicU64,
}

impl Waits {
    /// Those of the request that this task answers. `None` for work that no request asked for.
    pub fn current() -> Option<Arc<Waits>> {
        WAITS.try_with(Arc::clone).ok()
    }

    pub fn add_reader(&self, waited: Duration) {
        self.reader
            .fetch_add(microseconds(waited), Ordering::Relaxed);
    }

    pub fn add_writer(&self, waited: Duration) {
        self.writer
            .fetch_add(microseconds(waited), Ordering::Relaxed);
    }
}

fn microseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

/// Does the work of a request, and logs it when it was slow. `method` is one that the helper has.
pub async fn measure<Answer>(
    log: &Log,
    method: &str,
    work: impl Future<Output = Answer>,
) -> Answer {
    let waits = Arc::new(Waits::default());
    let start = Instant::now();
    let answer = WAITS.scope(Arc::clone(&waits), work).await;
    let took = start.elapsed();
    if took > SLOW {
        let reader = waits.reader.load(Ordering::Relaxed) / 1000;
        let writer = waits.writer.load(Ordering::Relaxed) / 1000;
        let took = took.as_millis();
        let ran = took.saturating_sub(u128::from(reader + writer));
        log.warn(&format!(
            "slow request {method}: {took} ms, of which {reader} ms waiting for a reader, {writer} ms waiting for the writer and {ran} ms at work. {}",
            load_text()
        ));
    }
    answer
}

/// How busy the PC is, as `load 3.20 on 8 cores, 12.50% of the time waiting for a disk, 7.0 GB of memory free`. The load is
/// that of the last minute, and the wait that of the last 10 seconds.
pub fn load_text() -> String {
    let read = |file| fs::read_to_string(file).unwrap_or_default();
    let (loads, pressure, memory) = (
        read("/proc/loadavg"),
        read("/proc/pressure/io"),
        read("/proc/meminfo"),
    );
    let load = loads.split(' ').next().unwrap_or_default();
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let waiting = value_after(&pressure, "avg10=").unwrap_or("?");
    let free = value_after(&memory, "MemAvailable:").and_then(|free| free.parse::<u64>().ok());
    let free = free.map_or("?".to_string(), |kilobytes| format_bytes(kilobytes * 1024));
    format!(
        "load {load} on {cores} cores, {waiting}% of the time waiting for a disk, {free} of memory free"
    )
}

/// The word that follows the first `name`.
fn value_after<'text>(text: &'text str, name: &str) -> Option<&'text str> {
    let (_, rest) = text.split_once(name)?;
    rest.split_whitespace().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_a_slow_request_is_logged_with_its_waits_apart() {
        let directory = tempfile::tempdir().unwrap();
        let log = Log::open(directory.path(), 1024 * 1024).unwrap();
        measure(&log, "usage.get", async {}).await;
        measure(&log, "chats.list", async {
            let waits = Waits::current().unwrap();
            waits.add_reader(Duration::from_millis(400));
            tokio::time::sleep(SLOW + Duration::from_millis(50)).await;
        })
        .await;

        let text = fs::read_to_string(directory.path().join("helper.log")).unwrap();
        assert_eq!(text.matches("slow request").count(), 1, "{text}");
        assert!(text.contains("slow request chats.list: "), "{text}");
        assert!(text.contains("400 ms waiting for a reader, 0 ms waiting for the writer"));
        assert!(!text.contains('?'), "{text}");
    }
}
