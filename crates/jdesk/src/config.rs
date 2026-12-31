//! The helper's settings, read from the environment and checked once at start.

use std::path::PathBuf;
use std::time::Duration;

use jdesk_store::Tier;

/// Where the installer puts the interface for the daily instance, from the home folder.
pub const INSTALLED_INTERFACE: &str = ".local/lib/jdesk/interface";

/// Where the installer puts the adapters for the daily instance, from the home folder.
pub const INSTALLED_ADAPTERS: &str = ".local/lib/jdesk/adapters";

/// Where the tests against a real agent run their chats, from the home folder.
const SCRATCH_FOLDER: &str = ".local/share/jdesk-scratch";

/// These win over the user's settings.
pub const IDLE_VARIABLE: &str = "JDESK_IDLE_MINUTES";
pub const LIVE_LIMIT_VARIABLE: &str = "JDESK_LIVE_LIMIT";
pub const BACKUP_VARIABLE: &str = "JDESK_BACKUP";

const USUAL_STALL: Duration = Duration::from_secs(5 * 60);

/// Which copy of jdesk this is. Each has its own data folder and lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instance {
    Daily,
    Dev,
    Test,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub instance: Instance,
    /// The folder that holds the database, logs and crash records.
    pub data: PathBuf,
    /// Where the daily backup goes. With none set, it goes where the user chose, or else inside the data folder.
    pub backup: Option<PathBuf>,
    /// The port on 127.0.0.1. Zero takes any free one, for the test instance only.
    pub port: u16,
    /// The port on 127.0.0.1 that shows the pages agents make. Zero works as for `port`.
    pub artefact_port: u16,
    /// The folder of the built interface. With none, the helper serves the API alone.
    pub interface: Option<PathBuf>,
    /// The folder whose `node_modules` holds the adapters of Claude and Codex. With none, neither can start.
    pub adapters: Option<PathBuf>,
    /// The folder of the tests against a real agent, for the daily instance only. Its chats are not listed.
    pub hidden_folder: Option<String>,
    /// The only folder whose chats from outside jdesk are listed. `None` for every folder.
    pub outside_folder: Option<String>,
    /// The login shell whose environment the agents are started with.
    pub shell: PathBuf,
    /// How many chats may have an agent running at once. `None` leaves it to the user's settings.
    pub live_limit: Option<usize>,
    /// How long a chat may do nothing before it goes to sleep. `None` leaves it to the user's settings.
    pub idle: Option<Duration>,
    /// How long a turn may go with no news before it is marked as stalled.
    pub stall: Duration,
    /// The program that stands in for every agent, for the test instance only.
    pub fake_agent: Option<PathBuf>,
    /// The program that stands in for `powershell.exe`, for the test instance only.
    pub fake_power_shell: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} is not set. See .env.example")]
    Missing(&'static str),

    #[error("{name} is {value:?}, but it must be {expected}")]
    Invalid {
        name: &'static str,
        value: String,
        expected: &'static str,
    },
}

impl Config {
    /// Reads and checks every setting. `variable` looks one up by name, as `std::env::var` does.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        // An empty value counts as not set.
        let variable = |name: &str| variable(name).filter(|value| !value.is_empty());

        let instance = match variable("JDESK_INSTANCE").as_deref() {
            None => return Err(ConfigError::Missing("JDESK_INSTANCE")),
            Some("daily") => Instance::Daily,
            Some("dev") => Instance::Dev,
            Some("test") => Instance::Test,
            Some(other) => {
                return Err(ConfigError::Invalid {
                    name: "JDESK_INSTANCE",
                    value: other.to_string(),
                    expected: "daily, dev or test",
                });
            }
        };

        let data = match (variable("JDESK_DATA"), instance) {
            (Some(path), _) => absolute_path("JDESK_DATA", path)?,
            (None, Instance::Test) => return Err(ConfigError::Missing("JDESK_DATA")),
            (None, Instance::Daily) => default_data_folder(&variable, "jdesk")?,
            (None, Instance::Dev) => default_data_folder(&variable, "jdesk_dev")?,
        };
        check_tier(instance, &data)?;
        check_socket_fits(&data)?;

        let backup = match variable(BACKUP_VARIABLE) {
            Some(path) => Some(absolute_path(BACKUP_VARIABLE, path)?),
            None => None,
        };

        let port = match variable("JDESK_PORT") {
            Some(value) => port_number(instance, "JDESK_PORT", value)?,
            None => match instance {
                Instance::Daily => 4820,
                Instance::Dev => 4821,
                Instance::Test => 0,
            },
        };
        let artefact_port = match variable("JDESK_ARTEFACT_PORT") {
            Some(value) => port_number(instance, "JDESK_ARTEFACT_PORT", value)?,
            None => match instance {
                Instance::Daily => 4830,
                Instance::Dev => 4831,
                Instance::Test => 0,
            },
        };

        let interface = match (variable("JDESK_INTERFACE"), instance) {
            (Some(path), _) => Some(absolute_path("JDESK_INTERFACE", path)?),
            (None, Instance::Daily) => Some(home(&variable)?.join(INSTALLED_INTERFACE)),
            (None, Instance::Dev | Instance::Test) => None,
        };

        let adapters = match (variable("JDESK_ADAPTERS"), instance) {
            (Some(path), _) => Some(absolute_path("JDESK_ADAPTERS", path)?),
            (None, Instance::Daily) => Some(home(&variable)?.join(INSTALLED_ADAPTERS)),
            (None, Instance::Dev | Instance::Test) => None,
        };

        let scratch = match (variable("JDESK_SCRATCH"), instance) {
            (_, Instance::Test) => None,
            (Some(path), _) => Some(absolute_path("JDESK_SCRATCH", path)?),
            (None, _) => Some(home(&variable)?.join(SCRATCH_FOLDER)),
        };
        let scratch = scratch.map(|folder| folder.display().to_string());
        let (hidden_folder, outside_folder) = match instance {
            Instance::Dev => (None, scratch),
            Instance::Daily | Instance::Test => (scratch, None),
        };

        let shell = match variable("SHELL") {
            Some(path) => absolute_path("SHELL", path)?,
            None => PathBuf::from("/bin/sh"),
        };

        let live_limit = match variable(LIVE_LIMIT_VARIABLE) {
            Some(value) => Some(live_limit(value)?),
            None => None,
        };
        let idle = minutes(&variable, IDLE_VARIABLE)?;
        let stall = minutes(&variable, "JDESK_STALL_MINUTES")?.unwrap_or(USUAL_STALL);

        let fake_agent = stand_in(&variable, instance, "JDESK_FAKE_AGENT")?;
        let fake_power_shell = stand_in(&variable, instance, "JDESK_FAKE_POWERSHELL")?;

        Ok(Config {
            instance,
            data,
            backup,
            port,
            artefact_port,
            interface,
            adapters,
            hidden_folder,
            outside_folder,
            shell,
            live_limit,
            idle,
            stall,
            fake_agent,
            fake_power_shell,
        })
    }
}

/// Reads the path of a program that takes the place of a real one in a test.
fn stand_in(
    variable: &impl Fn(&str) -> Option<String>,
    instance: Instance,
    name: &'static str,
) -> Result<Option<PathBuf>, ConfigError> {
    match variable(name) {
        Some(path) if instance == Instance::Test => absolute_path(name, path).map(Some),
        Some(value) => Err(ConfigError::Invalid {
            name,
            value,
            expected: "left out, except for the test instance",
        }),
        None => Ok(None),
    }
}

fn live_limit(value: String) -> Result<usize, ConfigError> {
    match value.parse() {
        Ok(limit) if limit > 0 => Ok(limit),
        _ => Err(ConfigError::Invalid {
            name: LIVE_LIMIT_VARIABLE,
            value,
            expected: "a whole number from 1",
        }),
    }
}

/// Reads a number of minutes, which may be a fraction.
fn minutes(
    variable: &impl Fn(&str) -> Option<String>,
    name: &'static str,
) -> Result<Option<Duration>, ConfigError> {
    const WEEK: f64 = 7.0 * 24.0 * 60.0;
    let Some(value) = variable(name) else {
        return Ok(None);
    };
    match value.parse::<f64>() {
        Ok(minutes) if minutes > 0.0 && minutes <= WEEK => {
            Ok(Some(Duration::from_secs_f64(minutes * 60.0)))
        }
        _ => Err(ConfigError::Invalid {
            name,
            value,
            expected: "a number of minutes, more than 0 and at most a week",
        }),
    }
}

fn default_data_folder(
    variable: &impl Fn(&str) -> Option<String>,
    name: &str,
) -> Result<PathBuf, ConfigError> {
    Ok(home(variable)?.join(".local/share").join(name))
}

fn home(variable: &impl Fn(&str) -> Option<String>) -> Result<PathBuf, ConfigError> {
    let home = variable("HOME").ok_or(ConfigError::Missing("HOME"))?;
    absolute_path("HOME", home)
}

/// The start address and the cookie hold the port, so only a test may leave the choice to the system.
fn port_number(instance: Instance, name: &'static str, value: String) -> Result<u16, ConfigError> {
    match value.parse() {
        Ok(0) if instance != Instance::Test => {}
        Ok(port) => return Ok(port),
        Err(_) => {}
    }
    Err(ConfigError::Invalid {
        name,
        value,
        expected: "a port number from 1 to 65535",
    })
}

fn absolute_path(name: &'static str, value: String) -> Result<PathBuf, ConfigError> {
    let path = PathBuf::from(&value);
    if !path.is_absolute() {
        return Err(ConfigError::Invalid {
            name,
            value,
            expected: "an absolute path",
        });
    }
    Ok(path)
}

/// Linux allows a socket file's path 107 bytes. The helper's socket is a file inside the data folder.
fn check_socket_fits(data: &std::path::Path) -> Result<(), ConfigError> {
    const LONGEST_SOCKET_PATH: usize = 107;
    if data.join(crate::control::SOCKET_NAME).as_os_str().len() <= LONGEST_SOCKET_PATH {
        return Ok(());
    }
    Err(ConfigError::Invalid {
        name: "JDESK_DATA",
        value: data.display().to_string(),
        expected: "a shorter path, of 95 characters or fewer",
    })
}

/// Stops one instance from opening another's data, such as a test run pointed at the daily folder.
fn check_tier(instance: Instance, data: &std::path::Path) -> Result<(), ConfigError> {
    let tier = Tier::of_folder(data);
    let (fits, expected) = match instance {
        Instance::Daily => (
            tier == Some(Tier::Daily),
            "a folder named jdesk, for the daily instance",
        ),
        Instance::Dev => (
            tier == Some(Tier::Dev),
            "a folder whose name ends in _dev, for the dev instance",
        ),
        Instance::Test => (
            matches!(tier, Some(Tier::Test | Tier::TestE2E)),
            "a folder whose name ends in _test or _test_e2e, for the test instance",
        ),
    };
    if fits {
        return Ok(());
    }
    Err(ConfigError::Invalid {
        name: "JDESK_DATA",
        value: data.display().to_string(),
        expected,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let values: HashMap<String, String> = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        Config::read(|name| values.get(name).cloned())
    }

    #[test]
    fn the_daily_instance_defaults_to_the_jdesk_folder() {
        let config = read(&[("JDESK_INSTANCE", "daily"), ("HOME", "/home/someone")]).unwrap();
        assert_eq!(
            config.data,
            PathBuf::from("/home/someone/.local/share/jdesk")
        );
        assert_eq!(config.backup, None);
        assert_eq!(config.shell, PathBuf::from("/bin/sh"));
    }

    #[test]
    fn the_dev_instance_defaults_to_its_own_folder() {
        let config = read(&[("JDESK_INSTANCE", "dev"), ("HOME", "/home/someone")]).unwrap();
        assert_eq!(
            config.data,
            PathBuf::from("/home/someone/.local/share/jdesk_dev")
        );
    }

    #[test]
    fn the_instance_must_be_set() {
        assert_eq!(
            read(&[("HOME", "/home/someone")]),
            Err(ConfigError::Missing("JDESK_INSTANCE"))
        );
        assert_eq!(
            read(&[("JDESK_INSTANCE", ""), ("HOME", "/home/someone")]),
            Err(ConfigError::Missing("JDESK_INSTANCE"))
        );
    }

    #[test]
    fn an_unknown_instance_is_refused() {
        let result = read(&[("JDESK_INSTANCE", "prod"), ("HOME", "/home/someone")]);
        assert!(matches!(
            result,
            Err(ConfigError::Invalid {
                name: "JDESK_INSTANCE",
                ..
            })
        ));
    }

    #[test]
    fn the_test_instance_needs_a_data_folder() {
        assert_eq!(
            read(&[("JDESK_INSTANCE", "test"), ("HOME", "/home/someone")]),
            Err(ConfigError::Missing("JDESK_DATA"))
        );
    }

    #[test]
    fn an_instance_can_not_open_another_tiers_folder() {
        let dev_on_daily = read(&[
            ("JDESK_INSTANCE", "dev"),
            ("JDESK_DATA", "/home/someone/.local/share/jdesk"),
        ]);
        assert!(matches!(
            dev_on_daily,
            Err(ConfigError::Invalid {
                name: "JDESK_DATA",
                ..
            })
        ));

        let test_on_dev = read(&[("JDESK_INSTANCE", "test"), ("JDESK_DATA", "/tmp/jdesk_dev")]);
        assert!(matches!(
            test_on_dev,
            Err(ConfigError::Invalid {
                name: "JDESK_DATA",
                ..
            })
        ));

        let daily_on_test = read(&[
            ("JDESK_INSTANCE", "daily"),
            ("JDESK_DATA", "/tmp/jdesk_test"),
        ]);
        assert!(matches!(
            daily_on_test,
            Err(ConfigError::Invalid {
                name: "JDESK_DATA",
                ..
            })
        ));
    }

    #[test]
    fn each_instance_has_its_own_port_and_only_a_test_may_take_any() {
        let port = |instance: &str, port: &str| {
            let config = read(&[
                ("JDESK_INSTANCE", instance),
                ("JDESK_PORT", port),
                (
                    "JDESK_DATA",
                    if instance == "test" {
                        "/tmp/jdesk_test"
                    } else {
                        ""
                    },
                ),
                ("HOME", "/home/someone"),
            ]);
            config.map(|config| config.port)
        };
        assert_eq!(port("daily", ""), Ok(4820));
        assert_eq!(port("dev", ""), Ok(4821));
        assert_eq!(port("test", ""), Ok(0));
        assert_eq!(port("daily", "5000"), Ok(5000));
        for (instance, value) in [
            ("daily", "0"),
            ("dev", "0"),
            ("test", "65536"),
            ("test", "web"),
        ] {
            assert!(port(instance, value).is_err(), "{instance} took {value}");
        }
    }

    #[test]
    fn the_limits_on_chats_take_only_numbers_that_make_sense() {
        let with = |name: &str, value: &str| {
            read(&[
                ("JDESK_INSTANCE", "daily"),
                ("HOME", "/home/someone"),
                (name, value),
            ])
        };
        let usual = with("JDESK_LIVE_LIMIT", "").unwrap();
        assert_eq!((usual.live_limit, usual.idle), (None, None));
        let set = with("JDESK_IDLE_MINUTES", "20").unwrap();
        assert_eq!(set.idle, Some(Duration::from_secs(20 * 60)));
        assert_eq!(usual.stall, Duration::from_secs(5 * 60));
        let half = with("JDESK_STALL_MINUTES", "0.5").unwrap();
        assert_eq!(half.stall, Duration::from_secs(30));

        for (name, value) in [
            ("JDESK_LIVE_LIMIT", "0"),
            ("JDESK_LIVE_LIMIT", "-1"),
            ("JDESK_IDLE_MINUTES", "0"),
            ("JDESK_IDLE_MINUTES", "NaN"),
            ("JDESK_STALL_MINUTES", "inf"),
        ] {
            assert!(with(name, value).is_err(), "{name} took {value}");
        }
    }

    #[test]
    fn only_a_test_can_replace_the_agents() {
        let result = read(&[
            ("JDESK_INSTANCE", "daily"),
            ("HOME", "/home/someone"),
            ("JDESK_FAKE_AGENT", "/work/fake-agent"),
        ]);
        assert!(matches!(
            result,
            Err(ConfigError::Invalid {
                name: "JDESK_FAKE_AGENT",
                ..
            })
        ));
    }

    #[test]
    fn a_data_folder_too_long_for_its_socket_is_refused() {
        let long = format!("/tmp/{}/jdesk_test", "a".repeat(90));
        let result = read(&[("JDESK_INSTANCE", "test"), ("JDESK_DATA", &long)]);
        assert!(matches!(
            result,
            Err(ConfigError::Invalid {
                name: "JDESK_DATA",
                ..
            })
        ));

        let fits = format!("/tmp/{}/jdesk_test", "a".repeat(79));
        assert!(read(&[("JDESK_INSTANCE", "test"), ("JDESK_DATA", &fits)]).is_ok());
    }

    #[test]
    fn a_relative_path_is_refused() {
        let result = read(&[
            ("JDESK_INSTANCE", "test"),
            ("JDESK_DATA", "data/jdesk_test"),
        ]);
        assert!(matches!(
            result,
            Err(ConfigError::Invalid {
                name: "JDESK_DATA",
                ..
            })
        ));

        let result = read(&[
            ("JDESK_INSTANCE", "test"),
            ("JDESK_DATA", "/tmp/jdesk_test"),
            ("JDESK_BACKUP", "backups"),
        ]);
        assert!(matches!(
            result,
            Err(ConfigError::Invalid {
                name: "JDESK_BACKUP",
                ..
            })
        ));
    }
}
