//! Keeps jdesk running with no window and no terminal open. A Windows task holds a WSL session from sign-in on, which
//! keeps WSL up.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use super::files;
use super::places::Places;
use super::record::Record;
use crate::config::ConfigError;
use crate::error::HelperError;
use crate::hold;
use crate::windows::{self, Scripts};

const SESSION_LIMIT: Duration = Duration::from_secs(30);
const LOOK_EVERY: Duration = Duration::from_millis(200);

/// How it is now, whatever was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Background {
    Off,
    On,
    /// The task is there and holds no session, for this reason.
    Failing(String),
}

/// Changes and reads it for the installed copy.
pub struct Switch<'a> {
    pub places: &'a Places,
    pub scripts: &'a Scripts,
}

/// Reads it, or changes it first, in the installed copy. `environment` is what a Windows program is started with.
pub fn read_or_turn(
    places: &Places,
    environment: Option<HashMap<String, String>>,
    is_on: Option<bool>,
) -> Result<Background, HelperError> {
    let mut scripts = Scripts::write_to(places.support.join("windows"))?;
    if let Some(environment) = environment {
        scripts = scripts.with_environment(environment);
    }
    let switch = Switch {
        places,
        scripts: &scripts,
    };
    let Some(is_on) = is_on else {
        return switch.read();
    };
    let mut record = Record::load(&places.record)?.ok_or(HelperError::NotInstalled)?;
    if is_on {
        return switch.turn_on(&mut record);
    }
    switch.turn_off(&mut record)?;
    Ok(Background::Off)
}

impl Switch<'_> {
    fn read(&self) -> Result<Background, HelperError> {
        if !self.scripts.has_start_task()? {
            return Ok(Background::Off);
        }
        if hold::is_held(&self.places.session_file) {
            return Ok(Background::On);
        }
        let log = read_log(&self.scripts.start_log_file()?);
        Ok(Background::Failing(reason(&log)))
    }

    /// Gives what it is once the task has had the time to open its session.
    pub fn turn_on(&self, record: &mut Record) -> Result<Background, HelperError> {
        let distribution = distribution(record)?;
        // First in the record, so an uninstall takes back what was done before a failure.
        record.in_background = true;
        record.save(&self.places.record)?;

        // A file from an earlier session would look like the new one.
        files::remove_if_present(&self.places.session_file)?;
        let log = self.scripts.start_log_file()?;
        let old_length = read_log(&log).len();
        // Windows may have started the task also when its answer did not come, and the session tells.
        let registered = self
            .scripts
            .register_start_task(&distribution, &self.places.program);
        if !matches!(registered, Err(HelperError::NoAnswer(_))) {
            registered?;
        }
        if wait_until(SESSION_LIMIT, || hold::is_held(&self.places.session_file)) {
            return Ok(Background::On);
        }
        let text = read_log(&log);
        // A log that has grown too large is started again.
        let new_text = text.get(old_length..).unwrap_or(&text);
        Ok(Background::Failing(reason(new_text)))
    }

    /// Leaves the helper running.
    fn turn_off(&self, record: &mut Record) -> Result<(), HelperError> {
        self.scripts.remove_start_task()?;
        // `jdesk hold` ends when this file is another one.
        hold::release(&self.places.session_file)?;
        self.scripts.remove_task_files()?;
        record.in_background = false;
        record.save(&self.places.record)
    }
}

fn reason(log: &str) -> String {
    let error = windows::start_error(log);
    error.unwrap_or_else(|| "the Windows task has opened no WSL session".to_string())
}

/// The name of the distro, which the task needs. A service does not know it.
fn distribution(record: &Record) -> Result<String, HelperError> {
    let own = std::env::var("WSL_DISTRO_NAME").ok();
    let name = own.or_else(|| record.distribution.clone());
    let name = name.ok_or(ConfigError::Missing("WSL_DISTRO_NAME"))?;
    check_distribution(name)
}

pub fn check_distribution(name: String) -> Result<String, HelperError> {
    if windows::is_plain_name(&name) {
        return Ok(name);
    }
    Err(HelperError::Config(ConfigError::Invalid {
        name: "WSL_DISTRO_NAME",
        value: name,
        expected: "a name of letters, digits, `.`, `_` and `-`, for the Windows task to start it",
    }))
}

/// The text of the task's log, and nothing when it can't be read. It only explains a failure.
fn read_log(log: &Path) -> String {
    let bytes = fs::read(log).unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn wait_until(limit: Duration, is_ready: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while !is_ready() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(LOOK_EVERY);
    }
    true
}
