//! What `jdesk status` reports, and how it is printed.

use jdesk_store::{DataFolder, MetaKey, Reader, StoreError, TableSize, folder_bytes, free_bytes};
use serde::{Deserialize, Serialize};

use crate::backups::Backups;
use crate::chats::{AwakeChat, InstalledAdapter, StartCount};
use crate::log_words::without_quoted;

const LOW_SPACE_BYTES: u64 = 20 * 1024 * 1024 * 1024;
const DAY_MILLISECONDS: i64 = 24 * 60 * 60 * 1000;
const BACKUP_LATE_AFTER_MILLISECONDS: i64 = 2 * DAY_MILLISECONDS;

/// The helper's state, as it travels from the helper to `jdesk status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub version: String,
    /// Where a browser reaches the helper.
    pub address: String,
    pub data_folder: String,
    pub running_since: Option<i64>,
    pub database_bytes: u64,
    pub tables: Vec<Table>,
    pub backups_bytes: u64,
    pub logs_bytes: u64,
    /// `None` in WSL until Windows is asked, because a distro can't see how full the drive under its disk file is.
    pub data_free_bytes: Option<u64>,
    pub backup_folder: String,
    /// False when the backups sit inside the data folder, where one disk failure takes both.
    pub backup_is_elsewhere: bool,
    pub backup_free_bytes: u64,
    /// False when the daily backup is off. An older helper says nothing of it.
    #[serde(default = "yes")]
    pub backup_is_on: bool,
    /// False when the folder is missing, or its drive is gone.
    #[serde(default = "yes")]
    pub backup_is_there: bool,
    pub last_backup_at: Option<i64>,
    pub last_backup_failed_at: Option<i64>,
    pub last_check_at: Option<i64>,
    pub last_check_failed_at: Option<i64>,
    pub programs: Vec<Program>,
    /// An older helper says nothing of them.
    #[serde(default)]
    pub adapters: Vec<InstalledAdapter>,
    /// The chats whose agent is running. An older helper says nothing of them.
    #[serde(default)]
    pub chats: Vec<LiveChat>,
    /// Why alerts can't be sent. An older helper sends none.
    #[serde(default)]
    pub alerts_problem: Option<String>,
    #[serde(default)]
    pub automatic_starts: Vec<StartCount>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveChat {
    pub id: String,
    pub folder: String,
    pub is_working: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub name: String,
    pub bytes: u64,
}

/// A program that jdesk runs. An older helper tells only the first two.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub name: String,
    pub path: Option<String>,
    #[serde(default)]
    pub is_agent: bool,
    #[serde(default)]
    pub version: Option<String>,
    /// Why an agent that is there can't be started.
    #[serde(default)]
    pub problem: Option<String>,
}

impl Program {
    fn line(&self) -> String {
        let path = self.path.as_deref().unwrap_or("not found");
        let version = self.version.as_ref();
        let version = version.map_or(String::new(), |version| format!(", version {version}"));
        format!("{:<14} {path}{version}", self.name)
    }
}

/// What the helper found on the PC.
pub struct Found {
    pub programs: Vec<Program>,
    pub adapters: Vec<InstalledAdapter>,
    pub alerts_problem: Option<String>,
    pub automatic_starts: Vec<StartCount>,
}

impl Status {
    pub fn gather(
        reader: &mut Reader,
        address: String,
        folder: &DataFolder,
        backups: &Backups,
        found: Found,
        awake: Vec<AwakeChat>,
    ) -> Result<Status, StoreError> {
        let mut chats = Vec::new();
        for AwakeChat { id, is_working } in awake {
            // A chat that is being made has a place before it has a row.
            if let Some(resume) = reader.resume_point(&id)? {
                chats.push(LiveChat {
                    id,
                    folder: resume.chat.folder,
                    is_working,
                });
            }
        }
        let tables = reader
            .table_sizes()?
            .into_iter()
            .map(|TableSize { name, bytes }| Table { name, bytes })
            .collect();
        let database_bytes = std::fs::metadata(folder.database_file())
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let backup = backups.state(reader)?;

        Ok(Status {
            version: env!("JDESK_VERSION").to_string(),
            address,
            data_folder: folder.root().display().to_string(),
            running_since: reader.meta_time(MetaKey::RunningSince)?,
            database_bytes,
            tables,
            backups_bytes: folder_bytes(&folder.backups())?,
            logs_bytes: folder_bytes(&folder.logs())?,
            data_free_bytes: if is_in_wsl() {
                None
            } else {
                Some(free_bytes(folder.root())?)
            },
            backup_folder: backup.folder,
            backup_is_elsewhere: backup.is_elsewhere,
            // A folder that is missing has none to report, and has a warning of its own.
            backup_free_bytes: backup.free_bytes.unwrap_or(0),
            backup_is_on: reader.settings()?.backup.is_on,
            backup_is_there: backup.is_there,
            last_backup_at: backup.last_at,
            last_backup_failed_at: backup.failed_at,
            last_check_at: reader.meta_time(MetaKey::LastCheckAt)?,
            last_check_failed_at: reader.meta_time(MetaKey::LastCheckFailedAt)?,
            programs: found.programs,
            adapters: found.adapters,
            chats,
            alerts_problem: found.alerts_problem,
            automatic_starts: found.automatic_starts,
        })
    }

    /// The same with what Windows says of the drive under WSL's disk file, when it says something.
    pub fn with_free_space(self, free: Option<u64>) -> Status {
        Status {
            data_free_bytes: free.or(self.data_free_bytes),
            ..self
        }
    }

    /// The same without the folders of the user's.
    pub fn for_others(mut self) -> Status {
        for chat in &mut self.chats {
            chat.folder = "a folder".to_string();
        }
        if self.backup_is_elsewhere {
            self.backup_folder = "a folder of the user's".to_string();
        }
        self.alerts_problem = self.alerts_problem.as_deref().map(without_quoted);
        self
    }

    /// Everything the user should act on. `now` is in UTC milliseconds.
    pub fn warnings(&self, now: i64) -> Vec<String> {
        let mut warnings = Vec::new();
        if let Some(free) = self.data_free_bytes.filter(|free| *free < LOW_SPACE_BYTES) {
            let free = format_bytes(free);
            warnings.push(format!("The data folder's disk has {free} free."));
        }
        if self.backup_is_on {
            self.warn_about_backups(now, &mut warnings);
        }
        if self.last_check_failed_at.is_some() {
            warnings
                .push("The last check of the database failed. The log has the reason.".to_string());
        }
        self.warn_about_programs(&mut warnings);
        for adapter in &self.adapters {
            if adapter.version.is_none() {
                warnings.push(format!("{} is not installed.", adapter.package));
            }
        }
        if let Some(problem) = &self.alerts_problem {
            warnings.push(format!("Alerts can't be sent: {problem}."));
        }
        warnings
    }

    /// One agent is enough, so a missing one is worth a warning only when all are.
    fn warn_about_programs(&self, warnings: &mut Vec<String>) {
        let (agents, others): (Vec<&Program>, Vec<&Program>) =
            self.programs.iter().partition(|program| program.is_agent);
        for program in others {
            if program.path.is_none() {
                warnings.push(format!(
                    "{} is not on the login shell's PATH.",
                    program.name
                ));
            }
        }
        if !agents.is_empty() && agents.iter().all(|agent| agent.path.is_none()) {
            warnings.push(
                "No agent is installed. The Settings page has the commands that install one."
                    .to_string(),
            );
        }
        for problem in agents.iter().filter_map(|agent| agent.problem.as_ref()) {
            warnings.push(format!("{problem}."));
        }
    }

    fn warn_about_backups(&self, now: i64, warnings: &mut Vec<String>) {
        if !self.backup_is_there {
            warnings.push(format!(
                "The backup folder {} isn't there, so no backup is made. Is its drive gone?",
                self.backup_folder
            ));
            return;
        }
        if self.backup_is_elsewhere && self.backup_free_bytes < LOW_SPACE_BYTES {
            warnings.push(format!(
                "The backup folder's disk has {} free.",
                format_bytes(self.backup_free_bytes)
            ));
        }
        if !self.backup_is_elsewhere {
            warnings.push(
                "Backups are inside the data folder. Choose a folder on another disk in the settings."
                    .to_string(),
            );
        }
        if self.last_backup_failed_at.is_some() {
            warnings.push("The last backup failed. The log has the reason.".to_string());
        }
        let is_late = self
            .last_backup_at
            .is_none_or(|time| now - time > BACKUP_LATE_AFTER_MILLISECONDS);
        if is_late && self.last_backup_failed_at.is_none() {
            warnings.push("No backup has been made in the last two days.".to_string());
        }
    }

    /// The report `jdesk status` prints. `access_warning` is about who can open the backup folder.
    pub fn report(&self, now: i64, access_warning: Option<String>) -> String {
        let mut lines = vec![
            format!("jdesk {}", self.version),
            format!("Address        {}", self.address),
            format!("Data folder    {}", self.data_folder),
            format!("Running since  {}", format_time(self.running_since)),
            String::new(),
            format!("Database       {}", format_bytes(self.database_bytes)),
        ];
        for table in &self.tables {
            lines.push(format!(
                "  {:<22} {}",
                table.name,
                format_bytes(table.bytes)
            ));
        }
        lines.push(format!(
            "Backups here   {}",
            format_bytes(self.backups_bytes)
        ));
        lines.push(format!("Logs           {}", format_bytes(self.logs_bytes)));
        if let Some(free) = self.data_free_bytes {
            lines.push(format!("Free space     {}", format_bytes(free)));
        }
        lines.push(String::new());
        lines.push(format!("Backup folder  {}", self.backup_folder));
        if self.backup_is_elsewhere {
            let free = format_bytes(self.backup_free_bytes);
            lines.push(format!("Free space     {free}"));
        }
        lines.push(format!(
            "Last backup    {}{}",
            format_time(self.last_backup_at),
            if self.backup_is_on {
                ""
            } else {
                ". The daily backup is off"
            }
        ));
        lines.push(format!(
            "Last check     {}",
            format_time(self.last_check_at)
        ));
        lines.push(String::new());
        for program in &self.programs {
            lines.push(program.line());
        }
        for adapter in &self.adapters {
            let version = adapter.version.as_deref().unwrap_or("not installed");
            let tested = adapter.tested_version.as_deref();
            let tested = tested.map_or(String::new(), |tested| format!(", tested with {tested}"));
            lines.push(format!("{} {version}{tested}", adapter.package));
        }

        lines.push(String::new());
        lines.push(format!("Chats awake    {}", self.chats.len()));
        for chat in &self.chats {
            let state = if chat.is_working { "working" } else { "idle" };
            lines.push(format!("  {state:<8} {}  in {}", chat.id, chat.folder));
        }

        if !self.automatic_starts.is_empty() {
            lines.push(String::new());
            lines.push("Automatic starts in the last hour".to_string());
            for count in &self.automatic_starts {
                let reasons = count.reasons();
                let details = if reasons.is_empty() {
                    String::new()
                } else {
                    format!(" ({reasons})")
                };
                lines.push(format!(
                    "  {}: {}{details}",
                    count.agent.title(),
                    count.total
                ));
            }
        }

        let mut warnings = self.warnings(now);
        warnings.extend(access_warning);
        if !warnings.is_empty() {
            lines.push(String::new());
            lines.push("Warnings".to_string());
            lines.extend(warnings.into_iter().map(|warning| format!("  {warning}")));
        }
        lines.join("\n")
    }
}

fn is_in_wsl() -> bool {
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    kernel.to_lowercase().contains("microsoft")
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// A time in UTC milliseconds, written as `2026-12-31 23:59 UTC`.
fn format_time(time: Option<i64>) -> String {
    let Some(moment) =
        time.and_then(|time| time::OffsetDateTime::from_unix_timestamp(time / 1000).ok())
    else {
        return "never".to_string();
    };
    format!(
        "{} {:02}:{:02} UTC",
        moment.date(),
        moment.hour(),
        moment.minute()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;
    const GIGABYTE: u64 = 1024 * 1024 * 1024;

    fn healthy() -> Status {
        Status {
            version: "0.1.0".to_string(),
            address: "http://127.0.0.1:4820".to_string(),
            data_folder: "/data/jdesk_test".to_string(),
            running_since: Some(NOW - 1000),
            database_bytes: 4096,
            tables: vec![Table {
                name: "meta".to_string(),
                bytes: 4096,
            }],
            backups_bytes: 0,
            logs_bytes: 0,
            data_free_bytes: Some(100 * GIGABYTE),
            backup_folder: "/backups".to_string(),
            backup_is_elsewhere: true,
            backup_free_bytes: 100 * GIGABYTE,
            backup_is_on: true,
            backup_is_there: true,
            last_backup_at: Some(NOW - 1000),
            last_backup_failed_at: None,
            last_check_at: Some(NOW - 1000),
            last_check_failed_at: None,
            adapters: Vec::new(),
            programs: vec![Program {
                name: "node".to_string(),
                path: Some("/usr/bin/node".to_string()),
                ..Program::default()
            }],
            chats: Vec::new(),
            alerts_problem: None,
            automatic_starts: Vec::new(),
        }
    }

    #[test]
    fn a_healthy_helper_has_no_warnings() {
        assert_eq!(healthy().warnings(NOW), Vec::<String>::new());
    }

    #[test]
    fn warns_about_low_space_on_either_disk() {
        let status = Status {
            data_free_bytes: Some(19 * GIGABYTE),
            backup_free_bytes: GIGABYTE,
            ..healthy()
        };
        let warnings = status.warnings(NOW);
        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].contains("19.0 GB"));
    }

    #[test]
    fn a_free_space_that_nobody_knows_is_left_out_and_that_of_windows_counts() {
        let unknown = Status {
            data_free_bytes: None,
            backup_is_elsewhere: false,
            ..healthy()
        };
        assert!(!unknown.report(NOW, None).contains("Free space"));
        let told = unknown.with_free_space(Some(GIGABYTE));
        assert!(told.warnings(NOW)[0].contains("disk has 1.0 GB free"));
    }

    #[test]
    fn warns_when_backups_share_the_data_folder_and_skips_their_free_space() {
        let status = Status {
            backup_is_elsewhere: false,
            backup_free_bytes: 0,
            ..healthy()
        };
        let warnings = status.warnings(NOW);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("inside the data folder"));
    }

    #[test]
    fn warns_about_a_failed_or_missing_backup_once() {
        let failed = Status {
            last_backup_failed_at: Some(NOW),
            last_backup_at: None,
            ..healthy()
        };
        assert_eq!(failed.warnings(NOW).len(), 1);

        let late = Status {
            last_backup_at: Some(NOW - 3 * DAY_MILLISECONDS),
            ..healthy()
        };
        assert_eq!(
            late.warnings(NOW),
            ["No backup has been made in the last two days."]
        );
    }

    #[test]
    fn warns_about_a_failed_check_and_a_missing_program() {
        let status = Status {
            last_check_failed_at: Some(NOW),
            programs: vec![Program {
                name: "node".to_string(),
                ..Program::default()
            }],
            ..healthy()
        };
        assert_eq!(status.warnings(NOW).len(), 2);
    }

    #[test]
    fn warns_about_missing_agents_only_when_there_is_none() {
        let agent = |path: Option<&str>| Program {
            name: "claude".to_string(),
            path: path.map(str::to_string),
            is_agent: true,
            ..Program::default()
        };
        let with = |programs: Vec<Program>| Status {
            programs,
            ..healthy()
        };
        let one = with(vec![agent(Some("/usr/bin/claude")), agent(None)]);
        assert_eq!(one.warnings(NOW), Vec::<String>::new());
        assert_eq!(with(vec![agent(None), agent(None)]).warnings(NOW).len(), 1);
        let too_old = Program {
            problem: Some("Claude is too old".to_string()),
            ..agent(Some("/usr/bin/claude"))
        };
        assert_eq!(with(vec![too_old]).warnings(NOW), ["Claude is too old."]);
    }

    #[test]
    fn formats_sizes_and_times() {
        assert_eq!(format_bytes(512), "512 bytes");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * GIGABYTE), "5.0 GB");
        assert_eq!(format_time(None), "never");
        assert_eq!(format_time(Some(1_798_675_200_000)), "2026-12-31 00:00 UTC");
    }

    #[test]
    fn says_only_that_the_backup_folder_is_gone_and_nothing_when_the_backup_is_off() {
        let gone = Status {
            backup_is_there: false,
            backup_free_bytes: 0,
            last_backup_failed_at: Some(NOW),
            last_backup_at: None,
            ..healthy()
        };
        let warnings = gone.warnings(NOW);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("/backups isn't there"));
        let off = Status {
            backup_is_on: false,
            ..gone
        };
        assert_eq!(off.warnings(NOW), Vec::<String>::new());
        assert!(off.report(NOW, None).contains("The daily backup is off"));
    }
}
