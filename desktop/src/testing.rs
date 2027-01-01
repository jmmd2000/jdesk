//! A computer for the tests, which runs nothing.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use crate::computer::{Computer, Output, RunError};

/// A computer whose programs give the answers of a list, in order.
#[derive(Default)]
pub struct FakeComputer {
    pub answers: RefCell<VecDeque<Result<Output, RunError>>>,
    /// Given once the list is empty.
    pub last_answer: Option<Output>,
    pub calls: RefCell<Vec<String>>,
    /// How many tries of the port fail first.
    pub port_opens_after: usize,
    pub port_tries: Cell<usize>,
    pub pauses: Cell<usize>,
    /// Whether the package of WSL is missing.
    pub lacks_wsl: bool,
    /// What the last long program was given to read.
    pub input: RefCell<Vec<u8>>,
}

impl FakeComputer {
    pub fn with(answers: impl IntoIterator<Item = Result<Output, RunError>>) -> FakeComputer {
        FakeComputer {
            answers: RefCell::new(answers.into_iter().collect()),
            ..FakeComputer::default()
        }
    }

    pub fn calls_of(&self, program: &str) -> usize {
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

    fn run_long(
        &self,
        program: &str,
        arguments: &[&str],
        input: &[u8],
        on_line: &mut dyn FnMut(&str),
    ) -> Result<Output, RunError> {
        self.input.borrow_mut().extend(input);
        let output = self.run(program, arguments)?;
        output.printed.lines().for_each(on_line);
        Ok(output)
    }

    fn has_wsl(&self) -> bool {
        !self.lacks_wsl
    }

    fn answers(&self, _port: u16) -> bool {
        self.port_tries.set(self.port_tries.get() + 1);
        self.port_tries.get() > self.port_opens_after
    }

    fn pause(&self) {
        self.pauses.set(self.pauses.get() + 1);
    }
}

pub fn output(code: i32, printed: &str, errors: &str) -> Output {
    Output {
        code: Some(code),
        printed: printed.to_string(),
        errors: errors.to_string(),
    }
}
