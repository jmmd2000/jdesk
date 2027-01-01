//! Runs the scripts for Windows with `powershell.exe`.

use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use tokio::time::timeout;

use crate::config::Instance;
use crate::environment::Environment;

const PROGRAM: &str = "powershell.exe";
/// Where WSL has it, unless the user changed where the Windows drives go. Then it is on the `PATH`.
const USUAL_PLACE: &str = "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe";
/// The first start after a while can take some seconds.
const RUN_LIMIT: Duration = Duration::from_secs(30);

pub struct PowerShell {
    /// The full paths where it may be.
    places: Vec<PathBuf>,
    environment: Environment,
    /// The file with the variables of the open WSL session.
    session_file: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum PowerShellError {
    #[error("{PROGRAM} was not found")]
    Missing,
    #[error("{PROGRAM} did not start: {0}")]
    Start(#[source] std::io::Error),
    #[error("{PROGRAM} gave no answer in {} seconds", RUN_LIMIT.as_secs())]
    TooSlow,
}

impl PowerShell {
    /// A test instance runs only the stand-in that it was given, so no test can reach the PC's own.
    pub fn new(
        instance: Instance,
        stand_in: Option<PathBuf>,
        environment: Environment,
        session_file: PathBuf,
    ) -> PowerShell {
        let places = match instance {
            Instance::Test => stand_in.into_iter().collect(),
            Instance::Daily | Instance::Dev => {
                let on_path = environment.find_program(PROGRAM);
                [Some(PathBuf::from(USUAL_PLACE)), on_path]
                    .into_iter()
                    .flatten()
                    .collect()
            }
        };
        PowerShell {
            places,
            environment,
            session_file,
        }
    }

    /// The name of this WSL distro. Empty when nothing tells it.
    pub fn distribution(&self) -> String {
        let variables = self.environment.for_agent(&self.session_file);
        variables
            .get("WSL_DISTRO_NAME")
            .cloned()
            .unwrap_or_default()
    }

    pub fn find(&self) -> Result<&Path, PowerShellError> {
        let place = self.places.iter().find(|place| place.is_file());
        place.map(PathBuf::as_path).ok_or(PowerShellError::Missing)
    }

    /// Starts a script. Text for it goes to its standard input, and never into `script`. The program ends when the
    /// result is dropped.
    pub fn start(&self, script: &'static str) -> Result<Child, PowerShellError> {
        Command::new(self.find()?)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env_clear()
            .envs(self.environment.for_agent(&self.session_file))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(PowerShellError::Start)
    }

    /// Runs a script with this input and waits for its end.
    pub async fn run(&self, script: &'static str, input: &str) -> Result<Output, PowerShellError> {
        let mut child = self.start(script)?;
        let writing = child.stdin.take();
        let run = async {
            if let Some(mut writing) = writing {
                // A script that ends before it has read everything says why itself.
                let _ = writing.write_all(input.as_bytes()).await;
            }
            child.wait_with_output().await
        };
        let ended = timeout(RUN_LIMIT, run).await;
        ended
            .map_err(|_| PowerShellError::TooSlow)?
            .map_err(PowerShellError::Start)
    }
}
