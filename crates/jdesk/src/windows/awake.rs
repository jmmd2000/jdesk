//! Keeps the PC from going to sleep by itself while a chat works.
//!
//! A script does it for as long as it runs. It ends when its input closes, which also happens when the helper crashes
//! or WSL stops, and after a minute without a line from here.

use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::process::Child;
use tokio::time::{Instant, MissedTickBehavior, timeout};

use super::Windows;
use super::power_shell::PowerShellError;

const KEEP_AWAKE: &str = include_str!("../../../../packaging/windows/keep-awake.ps1");
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// The script ends after a minute with no line.
const LINE_EVERY: Duration = Duration::from_secs(20);
const END_LIMIT: Duration = Duration::from_secs(5);
/// A script that can't run is not tried more often than this.
const PAUSE_BETWEEN_STARTS: Duration = Duration::from_secs(60);

struct Keeper {
    script: Child,
    started_at: Instant,
    next_line_at: Instant,
}

impl Windows {
    /// Runs until the helper stops. `is_working` says whether a chat works now.
    pub async fn keep_awake(self: Arc<Self>, is_working: impl Fn() -> bool) {
        let mut timer = tokio::time::interval(LOOK_EVERY);
        timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut keeper: Option<Keeper> = None;
        let mut next_start_at = Instant::now();
        loop {
            timer.tick().await;
            let is_wanted = self.chosen().keep_awake && is_working();
            match keeper.take() {
                Some(running) if !is_wanted => running.end().await,
                Some(mut running) => {
                    if running.goes_on().await {
                        keeper = Some(running);
                    } else {
                        self.log
                            .warn("the script that keeps the PC awake ended early");
                        next_start_at = running.started_at + PAUSE_BETWEEN_STARTS;
                    }
                }
                None if is_wanted && Instant::now() >= next_start_at => {
                    next_start_at = Instant::now() + PAUSE_BETWEEN_STARTS;
                    match self.power_shell.start(KEEP_AWAKE) {
                        Ok(script) => {
                            keeper = Some(Keeper::new(script));
                            // The next chat that works needs it at once.
                            next_start_at = Instant::now();
                        }
                        // `jdesk status` says so.
                        Err(PowerShellError::Missing) => {}
                        Err(error) => {
                            self.log
                                .warn(&format!("could not keep the PC awake: {error}"));
                        }
                    }
                }
                None => {}
            }
        }
    }
}

impl Keeper {
    fn new(script: Child) -> Keeper {
        let now = Instant::now();
        Keeper {
            script,
            started_at: now,
            next_line_at: now + LINE_EVERY,
        }
    }

    /// Tells the script to go on, when it is time to. False when the script has ended.
    async fn goes_on(&mut self) -> bool {
        if !matches!(self.script.try_wait(), Ok(None)) {
            return false;
        }
        if Instant::now() < self.next_line_at {
            return true;
        }
        self.next_line_at = Instant::now() + LINE_EVERY;
        match &mut self.script.stdin {
            Some(input) => input.write_all(b"\n").await.is_ok(),
            None => false,
        }
    }

    async fn end(mut self) {
        // Closes its input.
        drop(self.script.stdin.take());
        if timeout(END_LIMIT, self.script.wait()).await.is_err() {
            // It ends by itself after a minute if this fails too.
            let _ = self.script.kill().await;
        }
    }
}
