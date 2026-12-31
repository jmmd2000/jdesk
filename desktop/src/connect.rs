//! Finds the helper of the daily copy, starts it when it doesn't run, and gets a start address from it.

use crate::address::StartAddress;
use crate::computer::{Computer, Output, RunError};
use crate::problem::Problem;

const WSL: &str = "wsl.exe";
/// Prints a start address. `--exec` starts no shell, so the path hangs off the home folder that `--cd ~` opens.
const OPEN: [&str; 7] = [
    "--cd",
    "~",
    "--exec",
    "/usr/bin/env",
    "JDESK_INSTANCE=daily",
    ".local/bin/jdesk",
    "open",
];
const START_SERVICE: [&str; 5] = ["--exec", "systemctl", "--user", "start", "jdesk.service"];
const TASKS: &str = "schtasks.exe";
/// The task that the helper's install registers. It keeps WSL running after the window has closed.
const START_TASK: [&str; 3] = ["/run", "/tn", "jdesk helper"];
/// What `env` answers when the program is not there.
const NO_SUCH_PROGRAM: i32 = 127;
/// How `jdesk` starts each of its error messages.
const ERROR_START: &str = "jdesk: ";
/// Tries with a pause of a second between.
const START_TRIES: usize = 60;
const REACH_TRIES: usize = 30;

/// Returns once the helper has given an address and Windows can reach it.
pub fn connect(computer: &impl Computer) -> Result<StartAddress, Problem> {
    let address = match ask(computer)? {
        Answer::Address(address) => address,
        Answer::Silent { .. } => start(computer)?,
    };
    for _ in 0..REACH_TRIES {
        if computer.answers(address.port()) {
            return Ok(address);
        }
        computer.pause();
    }
    Err(Problem::OutOfReach {
        port: address.port(),
    })
}

enum Answer {
    Address(StartAddress),
    /// The program is there, and no helper answers it.
    Silent {
        details: String,
    },
}

fn ask(computer: &impl Computer) -> Result<Answer, Problem> {
    let output = run_in_wsl(computer, &OPEN)?;
    if output.code == Some(0) {
        return StartAddress::read(&output.printed)
            .map(Answer::Address)
            .ok_or(Problem::WrongAddress);
    }
    let details = words_of(&output);
    if output.code == Some(NO_SUCH_PROGRAM) {
        return Err(Problem::NotInstalled { details });
    }
    // wsl.exe may write a warning of its own before the program's message.
    let is_from_jdesk = output
        .errors
        .lines()
        .any(|line| line.starts_with(ERROR_START));
    if is_from_jdesk {
        return Ok(Answer::Silent { details });
    }
    Err(Problem::WslFailed { details })
}

/// Starts the task, then the service. A task that already runs doesn't start a service that was stopped.
fn start(computer: &impl Computer) -> Result<StartAddress, Problem> {
    let task = computer
        .run(TASKS, &START_TASK)
        .map_err(|error| Problem::NotInstalled {
            details: format!("{TASKS}: {error}"),
        })?;
    if task.code != Some(0) {
        return Err(Problem::NotInstalled {
            details: words_of(&task),
        });
    }

    let mut has_started = false;
    let mut last_words = String::new();
    for _ in 0..START_TRIES {
        // The user's systemd can still be on its way just after WSL has started, so a failure is tried again.
        if !has_started {
            let service = run_in_wsl(computer, &START_SERVICE)?;
            has_started = service.code == Some(0);
            last_words = words_of(&service);
        }
        match ask(computer)? {
            Answer::Address(address) => return Ok(address),
            Answer::Silent { details } if has_started => last_words = details,
            Answer::Silent { .. } => {}
        }
        computer.pause();
    }
    Err(Problem::DidNotStart {
        details: last_words,
    })
}

fn run_in_wsl(computer: &impl Computer, arguments: &[&str]) -> Result<Output, Problem> {
    computer.run(WSL, arguments).map_err(|error| match error {
        RunError::Missing => Problem::NoWsl,
        RunError::TooSlow | RunError::Failed(_) => Problem::WslFailed {
            details: format!("{WSL}: {error}"),
        },
    })
}

/// What a failed program said. wsl.exe prints its own errors as normal output.
fn words_of(output: &Output) -> String {
    [output.errors.trim(), output.printed.trim()]
        .join("\n")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    use super::*;

    /// A computer whose programs give the answers of a list, in order.
    #[derive(Default)]
    struct FakeComputer {
        answers: RefCell<VecDeque<Result<Output, RunError>>>,
        /// Given once the list is empty.
        last_answer: Option<Output>,
        calls: RefCell<Vec<String>>,
        /// How many tries of the port fail first.
        port_opens_after: usize,
        port_tries: Cell<usize>,
        pauses: Cell<usize>,
    }

    impl FakeComputer {
        fn with(answers: impl IntoIterator<Item = Result<Output, RunError>>) -> FakeComputer {
            FakeComputer {
                answers: RefCell::new(answers.into_iter().collect()),
                ..FakeComputer::default()
            }
        }

        fn calls_of(&self, program: &str) -> usize {
            let calls = self.calls.borrow();
            calls.iter().filter(|call| call.contains(program)).count()
        }
    }

    impl Computer for FakeComputer {
        fn run(&self, program: &str, arguments: &[&str]) -> Result<Output, RunError> {
            let call = format!("{program} {}", arguments.join(" "));
            self.calls.borrow_mut().push(call);
            match self.answers.borrow_mut().pop_front() {
                Some(answer) => answer,
                None => Ok(self.last_answer.clone().unwrap()),
            }
        }

        fn answers(&self, _port: u16) -> bool {
            self.port_tries.set(self.port_tries.get() + 1);
            self.port_tries.get() > self.port_opens_after
        }

        fn pause(&self) {
            self.pauses.set(self.pauses.get() + 1);
        }
    }

    fn output(code: i32, printed: &str, errors: &str) -> Output {
        Output {
            code: Some(code),
            printed: printed.to_string(),
            errors: errors.to_string(),
        }
    }

    fn address() -> Output {
        let token = "0a".repeat(32);
        output(
            0,
            &format!("http://127.0.0.1:4820/start?token={token}\n"),
            "",
        )
    }

    fn silent() -> Output {
        output(1, "", "wsl: a warning\njdesk: no jdesk is running\n")
    }

    fn done() -> Output {
        output(0, "", "")
    }

    #[test]
    fn a_running_helper_is_only_asked_for_an_address() {
        let computer = FakeComputer::with([Ok(address())]);
        assert_eq!(connect(&computer).unwrap().port(), 4820);
        assert_eq!(
            *computer.calls.borrow(),
            ["wsl.exe --cd ~ --exec /usr/bin/env JDESK_INSTANCE=daily .local/bin/jdesk open"]
        );
    }

    #[test]
    fn a_stopped_helper_is_started_once_and_waited_for() {
        let computer = FakeComputer::with([
            Ok(silent()),
            Ok(done()),
            Ok(output(1, "", "no bus yet")),
            Ok(silent()),
            Ok(done()),
            Ok(silent()),
            Ok(address()),
        ]);
        assert!(connect(&computer).is_ok());
        assert_eq!(computer.calls_of("schtasks.exe"), 1);
        assert_eq!(computer.calls_of("systemctl"), 2);
        assert_eq!(computer.pauses.get(), 2);
    }

    #[test]
    fn a_helper_that_never_answers_gives_its_last_words() {
        let mut computer = FakeComputer::with([Ok(silent()), Ok(done()), Ok(done())]);
        computer.last_answer = Some(silent());
        let Err(Problem::DidNotStart { details }) = connect(&computer) else {
            panic!("the helper started");
        };
        assert!(details.contains("no jdesk is running"));
        assert_eq!(computer.pauses.get(), START_TRIES);
    }

    #[test]
    fn a_service_that_fails_says_why() {
        let mut computer = FakeComputer::with([Ok(silent()), Ok(done())]);
        computer.last_answer = Some(output(5, "", "jdesk: not found"));
        let Err(Problem::DidNotStart { details }) = connect(&computer) else {
            panic!("the helper started");
        };
        assert_eq!(details, "jdesk: not found");
    }

    #[test]
    fn a_missing_program_or_task_means_not_installed() {
        let no_program = output(127, "", "/usr/bin/env: no such file");
        let no_task = output(1, "", "ERROR: The system cannot find the file specified.");
        for answers in [vec![Ok(no_program)], vec![Ok(silent()), Ok(no_task)]] {
            let computer = FakeComputer::with(answers);
            let result = connect(&computer);
            assert!(matches!(result, Err(Problem::NotInstalled { .. })));
        }
    }

    #[test]
    fn a_failure_of_wsl_is_told_apart_from_one_of_the_helper() {
        let missing = FakeComputer::with([Err(RunError::Missing)]);
        assert_eq!(connect(&missing), Err(Problem::NoWsl));

        let slow = FakeComputer::with([Err(RunError::TooSlow)]);
        assert!(matches!(connect(&slow), Err(Problem::WslFailed { .. })));

        let no_distribution = "There is no distribution with the supplied name.";
        let broken = FakeComputer::with([Ok(output(-1, no_distribution, ""))]);
        assert_eq!(
            connect(&broken),
            Err(Problem::WslFailed {
                details: no_distribution.to_string()
            })
        );
    }

    #[test]
    fn a_wrong_address_is_refused_and_not_repeated() {
        let computer =
            FakeComputer::with([Ok(output(0, "http://example.com:4820/start?token=one", ""))]);
        assert_eq!(connect(&computer), Err(Problem::WrongAddress));
        let notice = Problem::WrongAddress.notice();
        assert_eq!(notice.details, "");
        assert_eq!(computer.port_tries.get(), 0);
    }

    #[test]
    fn waits_until_windows_reaches_the_port_and_then_gives_up() {
        let mut computer = FakeComputer::with([Ok(address())]);
        computer.port_opens_after = 3;
        assert!(connect(&computer).is_ok());
        assert_eq!(computer.pauses.get(), 3);

        let mut computer = FakeComputer::with([Ok(address())]);
        computer.port_opens_after = usize::MAX;
        assert_eq!(connect(&computer), Err(Problem::OutOfReach { port: 4820 }));
        assert_eq!(computer.port_tries.get(), REACH_TRIES);
    }
}
