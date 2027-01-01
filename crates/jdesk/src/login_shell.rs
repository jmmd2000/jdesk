//! Keeps the environment of the login shell, and reads it again to find what was installed since.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use crate::environment::{self, Environment, Source};

pub const SHELL_LIMIT: Duration = Duration::from_secs(20);

pub struct LoginShell {
    shell: PathBuf,
    last_good_file: PathBuf,
    environment: RwLock<Arc<Environment>>,
    /// When the shell was last asked. Held while it is asked, so that it is asked once at a time.
    asked_at: Mutex<Instant>,
}

impl LoginShell {
    pub async fn open(shell: PathBuf, last_good_file: PathBuf) -> (LoginShell, Source) {
        let (environment, source) = environment::read(&shell, SHELL_LIMIT, &last_good_file).await;
        let login_shell = LoginShell {
            shell,
            last_good_file,
            environment: RwLock::new(Arc::new(environment)),
            asked_at: Mutex::new(Instant::now()),
        };
        (login_shell, source)
    }

    pub fn environment(&self) -> Arc<Environment> {
        let environment = self.environment.read();
        Arc::clone(&environment.unwrap_or_else(PoisonError::into_inner))
    }

    /// Asks the shell again, unless it was asked less than `rest` ago. The environment stays when the shell fails.
    pub async fn read_again(&self, rest: Duration) {
        let mut asked_at = self.asked_at.lock().await;
        if asked_at.elapsed() < rest {
            return;
        }
        let read = environment::read(&self.shell, SHELL_LIMIT, &self.last_good_file).await;
        *asked_at = Instant::now();
        if let (environment, Source::Shell) = read {
            let mut current = self
                .environment
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            *current = Arc::new(environment);
        }
    }
}
