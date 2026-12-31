//! Puts the helper in WSL, or brings an older one up to the version of the window. The `install` of the release does the
//! work. It is packaging/release/install, and it says how far it is and why it stops.

use url::Url;
use url::form_urlencoded::Serializer;

use crate::computer::{Computer, Output, RunError};
use crate::connect::{HOME, NO_SUCH_PROGRAM, WSL, problem_of, words_of};
use crate::links::OWN_HOST;
use crate::problem::Problem;

const VERSION: [&str; 5] = [
    HOME[0],
    HOME[1],
    "--exec",
    "/usr/bin/env",
    ".local/bin/jdesk",
];
/// The archive comes in through the input, so it arrives also when WSL has no Windows drives.
const UNPACK: &str =
    "rm -rf .cache/jdesk-setup && mkdir -p .cache/jdesk-setup && tar -xzf - -C .cache/jdesk-setup";
const INSTALL: &str = ".cache/jdesk-setup/jdesk/install";
const CLEAN_UP: [&str; 6] = [
    HOME[0],
    HOME[1],
    "--exec",
    "/bin/rm",
    "-rf",
    ".cache/jdesk-setup",
];
/// How the install starts the line of a new step.
const STEP_START: &str = "==> ";
const MOST_LINES: usize = 12;

/// How far the setup is. The page has them in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Copy,
    Check,
    Fetch,
    Install,
    Start,
}

impl Step {
    fn number(self) -> usize {
        self as usize
    }

    fn read(line: &str) -> Option<Step> {
        match line.strip_prefix(STEP_START)? {
            "Check" => Some(Step::Check),
            "Fetch" => Some(Step::Fetch),
            "Install" => Some(Step::Install),
            _ => None,
        }
    }
}

/// What has to happen in WSL before the window can open the helper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    Nothing,
    Install,
    Update { from: String },
}

/// `own` is the version of the window. A helper that is as new or newer stays.
pub fn need(computer: &impl Computer, own: &str) -> Result<Need, Problem> {
    let mut arguments = VERSION.to_vec();
    arguments.push("--version");
    let output = computer
        .run(WSL, &arguments)
        .map_err(|error| problem_of(&error))?;
    if output.code == Some(NO_SUCH_PROGRAM) {
        return Ok(Need::Install);
    }
    if output.code != Some(0) {
        return Err(Problem::of_wsl(computer, words_of(&output)));
    }
    let printed = output.printed.trim();
    let installed = printed.strip_prefix("jdesk ").unwrap_or(printed);
    let is_older = match (numbers(installed), numbers(own)) {
        (Some(installed), Some(own)) => installed < own,
        _ => false,
    };
    if is_older {
        return Ok(Need::Update {
            from: installed.to_string(),
        });
    }
    Ok(Need::Nothing)
}

/// The page of a step. Only what comes after the `#` changes from one step to the next, so the page stays.
pub fn page(step: Step, need: &Need, own: &str) -> Result<Url, url::ParseError> {
    let mut texts = Serializer::new(String::new());
    texts.append_pair("step", &step.number().to_string());
    if let Need::Update { from } = need {
        texts.append_pair("from", from).append_pair("to", own);
    }
    Url::parse(&format!("http://{OWN_HOST}/setup.html#{}", texts.finish()))
}

/// `1.2.3` as three numbers. `None` for any other text.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// Installs from the archive. `tell` hears of each step as it starts.
pub fn set_up(
    computer: &impl Computer,
    archive: &[u8],
    need: &Need,
    mut tell: impl FnMut(Step),
) -> Result<(), Problem> {
    let is_update = matches!(need, Need::Update { .. });
    tell(Step::Copy);
    let arguments = [HOME[0], HOME[1], "--exec", "/bin/sh", "-c", UNPACK];
    let copied = computer
        .run_long(WSL, &arguments, archive, &mut |_| {})
        .map_err(|error| problem_of(&error))?;
    if copied.code != Some(0) {
        return Err(Problem::NotSetUp {
            is_update,
            details: last_lines(&copied),
        });
    }

    let arguments = [HOME[0], HOME[1], "--exec", "/bin/sh", INSTALL];
    let installed = computer.run_long(WSL, &arguments, &[], &mut |line| {
        if let Some(step) = Step::read(line) {
            tell(step);
        }
    });
    // Best effort: the next setup starts with the same step.
    let _ = computer.run(WSL, &CLEAN_UP);
    let installed = installed.map_err(|error| match error {
        RunError::TooSlow(_) => Problem::NotSetUp {
            is_update,
            details: error.to_string(),
        },
        other => problem_of(&other),
    })?;
    match stop(&installed, is_update) {
        Some(problem) => Err(problem),
        None => {
            tell(Step::Start);
            Ok(())
        }
    }
}

/// Why the install stopped, by its exit code. `None` when it is done.
fn stop(output: &Output, is_update: bool) -> Option<Problem> {
    let problem = match output.code {
        Some(0) => return None,
        Some(11) => Problem::NoSystemd,
        Some(12) => Problem::NoNode,
        Some(13) => Problem::OldNode {
            details: found_node(output),
        },
        Some(14) => Problem::NoWindowsPrograms,
        Some(15) => Problem::NotFetched {
            details: last_lines(&without_last_error(output)),
        },
        Some(16) => Problem::ChatWorks,
        _ => Problem::NotSetUp {
            is_update,
            details: last_lines(output),
        },
    };
    Some(problem)
}

/// `Node v20.11.0`, from the line that says it is too old.
fn found_node(output: &Output) -> String {
    let line = output.errors.lines().last().unwrap_or_default();
    let found = line.split_once(" is ").map_or(line, |(found, _)| found);
    found.to_string()
}

/// The last error of the install repeats what the page says.
fn without_last_error(output: &Output) -> Output {
    let lines: Vec<&str> = output.errors.lines().collect();
    let kept = lines.split_last().map_or(&[][..], |(_, kept)| kept);
    Output {
        errors: kept.join("\n"),
        ..output.clone()
    }
}

/// The end of what it printed. The errors come last, because they say why.
fn last_lines(output: &Output) -> String {
    let lines: Vec<&str> = output
        .printed
        .lines()
        .chain(output.errors.lines())
        .filter(|line| !line.trim().is_empty() && !line.starts_with(STEP_START))
        .collect();
    let start = lines.len().saturating_sub(MOST_LINES);
    lines[start..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeComputer, output};

    fn need_with(answer: Output) -> Result<Need, Problem> {
        need(&FakeComputer::with([Ok(answer)]), "0.2.0")
    }

    fn done() -> Output {
        output(0, "", "")
    }

    fn update() -> Need {
        Need::Update {
            from: "0.1.0".to_string(),
        }
    }

    /// Runs the setup against an install that gives this answer. Gives the steps that it told of, too.
    fn set_up_with(need: &Need, install: Output) -> (Result<(), Problem>, Vec<Step>) {
        let computer = FakeComputer::with([Ok(done()), Ok(install), Ok(done())]);
        let mut steps = Vec::new();
        let result = set_up(&computer, b"archive", need, |step| steps.push(step));
        assert_eq!(*computer.input.borrow(), b"archive");
        assert_eq!(computer.calls_of("/bin/rm"), 1, "the files stay");
        (result, steps)
    }

    #[test]
    fn a_missing_or_older_helper_is_set_up_and_one_as_new_or_newer_is_left_alone() {
        assert_eq!(
            need_with(output(127, "", "no such file")),
            Ok(Need::Install)
        );
        assert_eq!(need_with(output(0, "jdesk 0.1.0\n", "")), Ok(update()));
        for version in ["0.2.0", "0.2.1", "0.10.0", "1.0.0", "of another kind"] {
            let answer = output(0, &format!("jdesk {version}\n"), "");
            assert_eq!(need_with(answer), Ok(Need::Nothing), "{version}");
        }
        assert!(need_with(output(-1, "WSL is broken", "")).is_err());
    }

    #[test]
    fn a_setup_tells_of_each_step_and_a_second_one_can_follow_a_stop() {
        let printed = "==> Check\n==> Fetch\nFetching\n==> Install\n==> Unknown\nPlaced\n";
        let (result, steps) = set_up_with(&Need::Install, output(0, printed, ""));
        assert_eq!(result, Ok(()));
        let all = [
            Step::Copy,
            Step::Check,
            Step::Fetch,
            Step::Install,
            Step::Start,
        ];
        assert_eq!(steps, all);

        let stopped = output(
            15,
            "==> Check\n==> Fetch\n",
            "no network\nnpm did not send\n",
        );
        let (result, steps) = set_up_with(&Need::Install, stopped);
        let details = "no network".to_string();
        assert_eq!(result, Err(Problem::NotFetched { details }));
        assert_eq!(steps, all[..3]);
        assert_eq!(
            set_up_with(&Need::Install, output(0, printed, "")).0,
            Ok(())
        );
    }

    #[test]
    fn each_stop_of_the_install_has_its_problem() {
        let stop = |code| {
            set_up_with(
                &update(),
                output(code, "", "Node v20.11.0 is too old. Update it.\n"),
            )
            .0
        };
        let details = "Node v20.11.0".to_string();
        assert_eq!(stop(11), Err(Problem::NoSystemd));
        assert_eq!(stop(12), Err(Problem::NoNode));
        assert_eq!(stop(13), Err(Problem::OldNode { details }));
        assert_eq!(stop(14), Err(Problem::NoWindowsPrograms));
        assert_eq!(stop(16), Err(Problem::ChatWorks));
        let Err(problem) = stop(1) else {
            panic!("the update went on");
        };
        assert_eq!(problem.to_string(), "jdesk wasn't updated");
    }

    #[test]
    fn a_failed_install_shows_the_end_of_what_it_said() {
        let printed: String = (0..40).map(|number| format!("line {number}\n")).collect();
        let failed = output(1, &format!("==> Install\n{printed}"), "jdesk: no space\n");
        let (Err(Problem::NotSetUp { details, is_update }), _) =
            set_up_with(&Need::Install, failed)
        else {
            panic!("the install went on");
        };
        assert!(!is_update);
        assert_eq!(details.lines().count(), MOST_LINES);
        assert!(details.ends_with("line 39\njdesk: no space"));
    }

    #[test]
    fn an_archive_that_does_not_arrive_stops_before_the_install() {
        let computer = FakeComputer::with([Ok(output(2, "", "tar: no space"))]);
        let result = set_up(&computer, b"archive", &Need::Install, |_| {});
        assert!(matches!(result, Err(Problem::NotSetUp { .. })));
        assert_eq!(computer.calls_of("wsl.exe"), 1);
    }

    #[test]
    fn only_the_end_of_the_address_changes_from_step_to_step() {
        let address = |step| page(step, &update(), "0.2.0").unwrap();
        let (copy, check) = (address(Step::Copy), address(Step::Check));
        assert_eq!(copy.path(), check.path());
        assert_eq!(check.fragment(), Some("step=1&from=0.1.0&to=0.2.0"));
    }
}
