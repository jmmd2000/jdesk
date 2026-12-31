//! Where the installer puts things. Every path hangs off the home and runtime folders.

use std::path::PathBuf;

use crate::config::{ConfigError, INSTALLED_ADAPTERS, INSTALLED_INTERFACE};
use crate::hold;

#[derive(Debug, Clone)]
pub struct Places {
    /// The program the service runs.
    pub program: PathBuf,
    /// The program that `program` replaced.
    pub previous_program: PathBuf,
    /// The built interface. The daily instance looks for it here.
    pub interface: PathBuf,
    /// The interface that `interface` replaced.
    pub previous_interface: PathBuf,
    /// The adapters of Claude and Codex. The daily instance looks for them here.
    pub adapters: PathBuf,
    /// The adapters that `adapters` replaced.
    pub previous_adapters: PathBuf,
    /// The systemd unit.
    pub unit: PathBuf,
    /// The settings the unit reads, such as `JDESK_BACKUP`.
    pub settings: PathBuf,
    /// The installer's own folder: its record, the interface, the adapters and the Windows scripts.
    pub support: PathBuf,
    /// The record of what the installer changed.
    pub record: PathBuf,
    /// The daily copy's data. The installer never writes or deletes it.
    pub data: PathBuf,
    /// The file `jdesk hold` writes for the service.
    pub session_file: PathBuf,
}

impl Places {
    /// `variable` looks an environment variable up by name, as `std::env::var` does.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Places, ConfigError> {
        let folder = |name: &'static str| {
            let value = variable(name).ok_or(ConfigError::Missing(name))?;
            let path = PathBuf::from(&value);
            if !path.is_absolute() {
                return Err(ConfigError::Invalid {
                    name,
                    value,
                    expected: "an absolute path",
                });
            }
            Ok(path)
        };
        let home = folder("HOME")?;
        let runtime = folder("XDG_RUNTIME_DIR")?;
        let support = home.join(".local/lib/jdesk");
        Ok(Places {
            program: home.join(".local/bin/jdesk"),
            previous_program: home.join(".local/bin/jdesk.previous"),
            interface: home.join(INSTALLED_INTERFACE),
            previous_interface: home.join(INSTALLED_INTERFACE).with_extension("previous"),
            adapters: home.join(INSTALLED_ADAPTERS),
            previous_adapters: home.join(INSTALLED_ADAPTERS).with_extension("previous"),
            unit: home.join(".config/systemd/user").join(hold::SERVICE),
            settings: home.join(".config/jdesk/service.env"),
            record: support.join("install.json"),
            support,
            data: home.join(".local/share/jdesk"),
            session_file: hold::session_file(&runtime),
        })
    }
}
