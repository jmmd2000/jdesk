//! The text that a user can save for someone who looks into a problem: the versions, the state of the helper, the settings
//! and the logs. It names no chat and no folder of the user's.

use std::fs;
use std::path::{Path, PathBuf};

use jdesk_core::page_log::PageSource;
use jdesk_core::settings::Settings;
use jdesk_core::version::Version;
use jdesk_store::{DataFolder, Reader};
use serde_json::Value;

use crate::clock;
use crate::config::Config;
use crate::environment::Environment;
use crate::log::FIRST_WORDS;
use crate::log_words::{Hidden, without_quoted};
use crate::slow::load_text;
use crate::status::Status;
use crate::windows::{About, PowerShell, about};

/// How much of the end of each log is in a report.
const MOST_LOG_BYTES: usize = 200 * 1024;
const MOST_CRASHES: usize = 10;

/// What a report is made of, beside the files of the data folder.
pub struct Parts {
    /// The page that asked. `None` for `jdesk report`.
    pub source: Option<PageSource>,
    /// Or why the helper did not tell.
    pub status: Result<Status, String>,
    pub settings: Option<Settings>,
    /// Or why Windows did not tell.
    pub windows: Result<About, String>,
}

/// Makes the report without a helper that answers. `reason` says why there is none.
pub async fn without_helper(config: Config, reason: String) -> String {
    let folder = DataFolder::open(&config.data);
    let settings = folder.as_ref().ok().and_then(read_settings);
    let parts = Parts {
        source: None,
        status: Err(reason),
        settings,
        windows: ask_windows(&config).await,
    };
    write(parts, &config.data)
}

/// Asks Windows from a program that is no helper.
pub async fn ask_windows(config: &Config) -> Result<About, String> {
    let power_shell = PowerShell::new(
        config.instance,
        config.fake_power_shell.clone(),
        Environment::own(),
        PathBuf::new(),
    );
    about(&power_shell).await
}

fn read_settings(folder: &DataFolder) -> Option<Settings> {
    Reader::open(folder).ok()?.settings().ok()
}

/// `data` is the data folder.
pub fn write(parts: Parts, data: &Path) -> String {
    let (about, no_windows) = match parts.windows {
        Ok(about) => (about, None),
        Err(reason) => (About::default(), Some(reason)),
    };
    let mut sections = vec![
        format!("jdesk report, {}", clock::now_text()),
        section("Versions", &versions(parts.source.as_ref(), &about)),
        section("PC", &computer()),
    ];
    if let Some(reason) = no_windows {
        sections.push(section("Windows", &format!("It did not answer: {reason}")));
    }
    let status = match parts.status {
        Ok(status) => status
            .with_free_space(about.disk_free_bytes)
            .for_others()
            .report(clock::now_milliseconds(), None),
        Err(reason) => reason,
    };
    sections.push(section("Status", &status));
    let settings = parts.settings.and_then(|settings| {
        let text = serde_json::to_string_pretty(&settings);
        text.ok()
    });
    let settings = settings.unwrap_or("They could not be read".to_string());
    sections.push(section("Settings", &settings));
    sections.push(section("Crashes", &crashes(&data.join("crashes"))));
    sections.push(section("window.log", &end_of(&about.window_log)));
    sections.push(section("start-wsl.log", &end_of(&about.start_log)));
    sections.push(section("helper.log", &helper_log(&data.join("logs"))));
    Hidden::read().hide(&sections.join("\n\n")) + "\n"
}

fn section(title: &str, text: &str) -> String {
    let text = if text.trim().is_empty() { "None" } else { text };
    format!("## {title}\n\n{}", text.trim_end())
}

fn versions(source: Option<&PageSource>, about: &About) -> String {
    let wsl = Version::find(&about.wsl).map(|version| version.to_string());
    let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let linux = release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="));
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let lines = [
        ("jdesk", env!("JDESK_VERSION").to_string()),
        ("Window", about.window.clone()),
        (
            "Browser",
            source.map(PageSource::to_string).unwrap_or_default(),
        ),
        ("Windows", about.windows.clone()),
        ("WSL", wsl.unwrap_or_default()),
        (
            "Linux",
            linux.unwrap_or_default().trim_matches('"').to_string(),
        ),
        ("Kernel", kernel.trim().to_string()),
    ];
    let line = |(name, value): (&str, String)| {
        let value = if value.is_empty() {
            "not known"
        } else {
            &value
        };
        format!("{name:<14} {value}")
    };
    lines.map(line).join("\n")
}

fn computer() -> String {
    let memory = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut lines = vec![load_text()];
    let shown = ["MemTotal", "MemAvailable", "SwapFree"];
    lines.extend(
        memory
            .lines()
            .filter(|line| shown.iter().any(|name| line.starts_with(name)))
            .map(str::to_string),
    );
    if let Ok(uptime) = fs::read_to_string("/proc/uptime") {
        let seconds = uptime.split('.').next().unwrap_or_default();
        lines.push(format!("WSL runs for {seconds} seconds"));
    }
    lines.join("\n")
}

/// The place and the message of the newest crashes.
fn crashes(folder: &Path) -> String {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut files: Vec<_> = entries.map(|entry| entry.path()).collect();
    files.sort();
    let newest = files.iter().rev().take(MOST_CRASHES);
    let lines = newest.filter_map(|file| {
        let text = fs::read_to_string(file).ok()?;
        let crash: Value = serde_json::from_str(&text).ok()?;
        let field = |name: &str| crash[name].as_str().unwrap_or("not known").to_string();
        // An older jdesk kept all of the message.
        let message = without_quoted(&field("message"));
        Some(format!(
            "{} jdesk {} at {}: {message}",
            field("at"),
            field("version"),
            field("place")
        ))
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The end of both files. What an older jdesk wrote can name folders, so it is left out.
fn helper_log(folder: &Path) -> String {
    let files = ["helper.log.1", "helper.log"].map(|name| {
        let bytes = fs::read(folder.join(name)).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let text = files.concat();
    let own = text.find(FIRST_WORDS).map(|place| {
        let start = text[..place].rfind('\n').map_or(0, |end| end + 1);
        &text[start..]
    });
    end_of(own.unwrap_or_default())
}

/// The last lines of a log, whole.
fn end_of(text: &str) -> String {
    let mut start = text.len().saturating_sub(MOST_LOG_BYTES);
    if start == 0 {
        return text.to_string();
    }
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let cut = &text[start..];
    let whole = cut.split_once('\n').map_or("", |(_, whole)| whole);
    format!("(the start is left out)\n{whole}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_an_older_jdesk_are_left_out() {
        let folder = tempfile::tempdir().unwrap();
        let old = "2026-12-30T10:00:00Z info ready: version 0.1.0\n2026-12-30T10:00:01Z warn no folder /work/garnet\n";
        let own =
            format!("2026-12-31T10:00:00Z{FIRST_WORDS}0.2.0\n2026-12-31T10:00:01Z info ready\n");
        fs::write(folder.path().join("helper.log"), old).unwrap();
        assert_eq!(helper_log(folder.path()), "");
        fs::write(folder.path().join("helper.log"), format!("{old}{own}")).unwrap();
        assert_eq!(helper_log(folder.path()), own);
    }

    #[test]
    fn a_long_log_starts_at_a_whole_line() {
        let line = "é".repeat(50);
        let text = format!("{line}\n").repeat(5000);
        let end = end_of(&text);
        assert!(end.len() < MOST_LOG_BYTES + 100);
        assert!(end.lines().skip(1).all(|kept| kept == line));
    }
}
