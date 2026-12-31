//! Runs the trace of a chat through the same rules as the live chat, and gives the writes it makes.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::agent::{Agent, read_line};
use crate::change::RecordWrite;
use crate::chat::{ChatState, Clocks, Effect, Event, Limits, Phase, step};
use crate::line::{LinePlace, RawLine, SentRequests};
use crate::record::{Agent as AgentKind, HoldReason};
use crate::recorder::{NextPositions, Recorder};

/// An event of the helper's own, as the trace keeps it. It has what a replay can't learn from the lines before it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnEvent {
    event: Event,
    /// The agent's last line that the chat had taken in. Later ones may stand before this event in the trace, because a
    /// line is traced when it is read.
    after: Option<LinePlace>,
    process: u32,
    /// The queue as it was. A prompt can come and go while there is no trace to note it in.
    queue: Vec<String>,
    queue_held: Option<HoldReason>,
    last_tick: Option<Clocks>,
    limits: Limits,
}

impl OwnEvent {
    /// `state` is the chat's state before the event.
    pub fn new(event: Event, state: &ChatState, after: Option<LinePlace>, limits: Limits) -> Self {
        OwnEvent {
            event,
            after,
            process: state.process,
            queue: state.queue.clone(),
            queue_held: state.queue_held,
            last_tick: state.last_tick,
            limits,
        }
    }
}

/// A line of a trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TracedLine<'a> {
    FromAgent(&'a str),
    ToAgent(&'a str),
    /// An `OwnEvent` as JSON.
    Own(&'a str),
}

/// What one step of the chat wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    /// UTC milliseconds.
    pub at: i64,
    pub writes: Vec<RecordWrite>,
}

type NewAgent = Box<dyn Fn(AgentKind) -> Arc<dyn Agent>>;

/// A chat that is run again from its trace. Give it each segment in order, and each line of one in order.
pub struct Replay {
    chat_id: String,
    new_agent: NewAgent,
    run: Option<Run>,
    recorded: Vec<Recorded>,
}

/// What a replay has once its first segment is known.
struct Run {
    segment_id: String,
    kind: AgentKind,
    agent: Arc<dyn Agent>,
    sent: SentRequests,
    state: ChatState,
    recorder: Recorder,
    limits: Limits,
    /// What the agent has said and the chat has not taken in yet.
    waiting: VecDeque<(Event, Clocks)>,
    last_at: i64,
}

impl Replay {
    /// `new_agent` gives an agent that has heard nothing yet.
    pub fn new(chat_id: String, new_agent: NewAgent) -> Replay {
        Replay {
            chat_id,
            new_agent,
            run: None,
            recorded: Vec::new(),
        }
    }

    pub fn start_segment(&mut self, segment_id: &str, kind: AgentKind) {
        let segment_id = segment_id.to_string();
        if let Some(run) = &mut self.run {
            run.take_waiting(None, &mut self.recorded);
            run.recorder.start_segment(segment_id.clone());
            run.segment_id = segment_id;
            run.kind = kind;
            return;
        }
        let next = NextPositions { thread: 1, turn: 1 };
        self.run = Some(Run {
            recorder: Recorder::new(self.chat_id.clone(), segment_id.clone(), next),
            segment_id,
            kind,
            agent: (self.new_agent)(kind),
            sent: SentRequests::default(),
            state: ChatState::asleep(Vec::new(), HoldReason::AgentStopped),
            limits: Limits {
                stall: Duration::MAX,
                long_running: Duration::MAX,
                agent_marks_late_turn_end: true,
                allows_own_wait: false,
                takes_messages: false,
                keeps_messages_for_requests: false,
            },
            waiting: VecDeque::new(),
            last_at: 0,
        });
    }

    /// Takes the line with this number. Fails for an own event that can't be read.
    pub fn take(
        &mut self,
        number: i64,
        at: Clocks,
        line: TracedLine,
    ) -> Result<(), serde_json::Error> {
        let Some(run) = &mut self.run else {
            return Ok(());
        };
        run.last_at = at.wall.0;
        match line {
            TracedLine::ToAgent(text) => run.sent.note_sent(text),
            TracedLine::FromAgent(text) => run.hear(number, at, text),
            TracedLine::Own(text) => {
                let own: OwnEvent = serde_json::from_str(text)?;
                if matches!(own.event, Event::StartAsked(_)) {
                    run.end_process(at.wall.0, &mut self.recorded);
                    run.agent = (self.new_agent)(run.kind);
                    run.sent = SentRequests::default();
                    run.state = ChatState {
                        standing_questions: std::mem::take(&mut run.state.standing_questions),
                        ..ChatState::asleep(Vec::new(), HoldReason::AgentStopped)
                    };
                    run.recorder.wake();
                } else if let Some(after) = &own.after {
                    run.take_waiting(Some(after), &mut self.recorded);
                }
                run.state.process = own.process;
                run.state.queue = own.queue;
                run.state.queue_held = own.queue_held;
                run.state.last_tick = own.last_tick;
                run.limits = own.limits;
                run.step(own.event, at, &mut self.recorded);
            }
        }
        Ok(())
    }

    /// Everything the chat wrote, in order.
    pub fn finish(mut self) -> Vec<Recorded> {
        if let Some(run) = &mut self.run {
            run.end_process(run.last_at, &mut self.recorded);
        }
        self.recorded
    }
}

impl Run {
    fn hear(&mut self, number: i64, at: Clocks, text: &str) {
        let place = LinePlace {
            segment_id: self.segment_id.clone(),
            number,
        };
        let line = RawLine::new(place, text);
        let process = self.state.process;
        for event in read_line(self.agent.as_ref(), &line, &mut self.sent, process) {
            self.waiting.push_back((event, at));
        }
    }

    /// Takes in what the agent has said up to a line, or all of it.
    fn take_waiting(&mut self, up_to: Option<&LinePlace>, recorded: &mut Vec<Recorded>) {
        while let Some((event, _)) = self.waiting.front() {
            let is_later = match (event.line(), up_to) {
                (Some(line), Some(last)) => {
                    line.segment_id != last.segment_id || line.number > last.number
                }
                _ => false,
            };
            if is_later {
                return;
            }
            if let Some((event, at)) = self.waiting.pop_front() {
                self.step(event, at, recorded);
            }
        }
    }

    /// Ends what still runs. The trace of a chat whose helper has crashed says nothing of its end.
    fn end_process(&mut self, at: i64, recorded: &mut Vec<Recorded>) {
        self.take_waiting(None, recorded);
        if self.state.phase != Phase::Asleep {
            let chat_id = self.recorder.chat_id().to_string();
            let writes = vec![RecordWrite::CutShort { chat_id }];
            recorded.push(Recorded { at, writes });
        }
    }

    /// An event that is refused changed nothing in the live chat either.
    fn step(&mut self, event: Event, at: Clocks, recorded: &mut Vec<Recorded>) {
        let Ok(step) = step(&self.state, event, at, &self.limits) else {
            return;
        };
        self.state = step.state;
        for effect in step.effects {
            if let Effect::Write(write) = effect {
                let writes = self.recorder.record(&write);
                let at = write.at;
                recorded.push(Recorded { at, writes });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::chat::{CancelTarget, StartOptions, SteadyTime, WallTime};
    use crate::claude::{self, ClaudeAgent};
    use crate::record::Table;
    use crate::summary::OLD_PROMPT;

    const LIMITS: Limits = Limits {
        stall: Duration::from_secs(300),
        long_running: Duration::from_secs(900),
        agent_marks_late_turn_end: true,
        allows_own_wait: false,
        takes_messages: false,
        keeps_messages_for_requests: false,
    };

    /// A trace whose chat has sent the prompt `p`, with the number of its next line.
    struct Traced {
        replay: Replay,
        state: ChatState,
        next: i64,
    }

    impl Traced {
        fn idle() -> Traced {
            let new_agent = |_| -> Arc<dyn Agent> {
                Arc::new(ClaudeAgent::new(claude::command(
                    Path::new(""),
                    Path::new(""),
                )))
            };
            let mut traced = Traced {
                replay: Replay::new("chat".to_string(), Box::new(new_agent)),
                state: ChatState::asleep(Vec::new(), HoldReason::AgentStopped),
                next: 0,
            };
            traced.replay.start_segment("s", AgentKind::Claude);
            let options = StartOptions {
                mode: "default".to_string(),
                model: None,
                effort: None,
                is_shared: false,
            };
            traced.own(Event::StartAsked(options), None);
            traced.own(Event::AgentReady { process: 1 }, None);
            traced
        }

        fn prompted() -> Traced {
            let mut traced = Traced::idle();
            let prompt_id = "p".to_string();
            traced.own(
                Event::PromptSubmitted {
                    prompt_id,
                    into_turn: false,
                },
                None,
            );
            traced.line(TracedLine::ToAgent(r#"{"id":1,"method":"session/prompt"}"#));
            traced
        }

        fn line(&mut self, line: TracedLine) -> i64 {
            let at = Clocks {
                steady: SteadyTime(self.next * 10),
                wall: WallTime(1_800_000_000_000 + self.next * 10),
            };
            self.replay.take(self.next, at, line).unwrap();
            self.next += 1;
            self.next - 1
        }

        /// Notes an event that came once the chat had taken in the line `after`.
        fn own(&mut self, event: Event, after: Option<i64>) {
            let after = after.map(|number| LinePlace {
                segment_id: "s".to_string(),
                number,
            });
            let own = OwnEvent::new(event.clone(), &self.state, after, LIMITS);
            self.line(TracedLine::Own(&json!(own).to_string()));
            let now = Clocks {
                steady: SteadyTime(0),
                wall: WallTime(0),
            };
            self.state = step(&self.state, event, now, &LIMITS).unwrap().state;
        }

        fn writes(self) -> Vec<RecordWrite> {
            let recorded = self.replay.finish();
            recorded.into_iter().flat_map(|one| one.writes).collect()
        }
    }

    fn turn_status(writes: &[RecordWrite]) -> Option<&str> {
        let status = |write: &'_ RecordWrite| match write {
            RecordWrite::Row(patch) if patch.table == Table::Turn => Some(patch.clone()),
            _ => None,
        };
        let patch = writes.iter().filter_map(status).next_back()?;
        ["running", "ended", "cancelled"]
            .into_iter()
            .find(|name| patch.fields["status"] == *name)
    }

    #[test]
    fn a_line_that_was_read_before_a_cancel_and_taken_in_after_it_comes_after_it() {
        let reply = TracedLine::FromAgent(r#"{"id":1,"result":{"stopReason":"end_turn"}}"#);
        let cancel = || Event::CancelAsked(CancelTarget::Turn("p".to_string()));

        let mut traced = Traced::prompted();
        traced.line(reply);
        traced.own(cancel(), None);
        assert_eq!(turn_status(&traced.writes()), Some("cancelled"));

        let mut traced = Traced::prompted();
        let number = traced.line(reply);
        traced.own(cancel(), Some(number));
        assert_eq!(turn_status(&traced.writes()), Some("ended"));
    }

    #[test]
    fn an_event_under_its_earlier_name_is_read() {
        let event = serde_json::from_str::<Event>(r#"{"NoteAsked":{"turn_id":"t"}}"#).unwrap();
        let turn_id = "t".to_string();
        assert_eq!(event, Event::SummaryAsked { turn_id });
    }

    #[test]
    fn a_turn_in_which_the_agent_wrote_a_summary_is_made_again() {
        let mut traced = Traced::idle();
        let turn_id = "s".to_string();
        traced.own(Event::SummaryAsked { turn_id }, None);
        let writes = traced.writes();
        let has = |table: Table, name: &str, value: &str| {
            writes.iter().any(|write| {
                matches!(write, RecordWrite::Row(patch) if patch.table == table && patch.fields.get(name) == Some(&json!(value)))
            })
        };
        assert!(has(Table::Turn, "kind", "summary"));
        assert!(has(Table::Message, "text", OLD_PROMPT));
    }

    #[test]
    fn a_trace_that_stops_in_a_turn_ends_with_what_ran_cut_short() {
        let traced = Traced::prompted();
        let writes = traced.writes();
        assert_eq!(turn_status(&writes), Some("running"));
        assert!(matches!(writes.last(), Some(RecordWrite::CutShort { .. })));
    }
}
