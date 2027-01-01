use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::change::{
    ALLOWED_BY, MessagePiece, SubagentChange, ToolCallChange, ToolKey, TurnClose, UsageChange,
};
use crate::mcp_use::{ServerCall, no_states};
use crate::options::{ChosenOptions, SessionOptions};
use crate::record::{ChatStatus, HoldReason, Role, Table};
use crate::standing_question::{StandingQuestion, answer_prompt_id};
use crate::subagent_tools::{SERVER_NAME, START_TOOL, WAIT_TOOL};

const LIMITS: Limits = Limits {
    stall: Duration::from_secs(300),
    long_running: Duration::from_secs(900),
    agent_marks_late_turn_end: true,
    allows_own_wait: false,
    takes_messages: false,
    keeps_messages_for_requests: false,
};
const TAKING: Limits = Limits {
    takes_messages: true,
    ..LIMITS
};
const UNMARKED: Limits = Limits {
    agent_marks_late_turn_end: false,
    ..LIMITS
};
const PROCESS: u32 = 3;

const END_SCOPE: Effect = Effect::EndScope { process: PROCESS };

// Builders

fn clocks(seconds: i64) -> Clocks {
    Clocks {
        steady: SteadyTime(seconds * 1000),
        wall: WallTime(1_800_000_000_000 + seconds * 1000),
    }
}

fn options() -> StartOptions {
    StartOptions {
        mode: "default".to_string(),
        model: Some("small".to_string()),
        effort: Some("low".to_string()),
        is_shared: false,
    }
}

fn idle() -> ChatState {
    ChatState {
        phase: Phase::Idle,
        process: PROCESS,
        last_tick: Some(clocks(0)),
        ..ChatState::asleep(Vec::new(), HoldReason::AgentStopped)
    }
}

fn starting() -> ChatState {
    ChatState {
        phase: Phase::Starting {
            since: Some(SteadyTime(0)),
        },
        ..idle()
    }
}

fn running() -> ChatState {
    ChatState {
        phase: Phase::Running,
        turn: Some(TurnState {
            id: "turn".to_string(),
            kind: TurnKind::Prompt,
            last_update: SteadyTime(0),
            tools_running: BTreeMap::new(),
            stalled: false,
            agent_message_id: None,
        }),
        ..idle()
    }
}

fn running_late() -> ChatState {
    let mut state = running();
    turn(&mut state).kind = TurnKind::Late;
    state
}

fn stopping(step: CancelStep) -> ChatState {
    ChatState {
        phase: Phase::Stopping {
            step,
            since: SteadyTime(0),
        },
        ..running()
    }
}

fn turn(state: &mut ChatState) -> &mut TurnState {
    state.turn.as_mut().unwrap()
}

fn with_tool(mut state: ChatState, id: &str) -> ChatState {
    let run = ToolRun {
        since: SteadyTime(0),
        marked_long: false,
    };
    turn(&mut state).tools_running.insert(key(id), run);
    state
}

fn subagent(state: Option<&str>) -> Change {
    Change::Subagent(SubagentChange {
        agent_session_id: "child".to_string(),
        state: state.map(str::to_string),
        ..SubagentChange::default()
    })
}

fn key(id: &str) -> ToolKey {
    tool_change(id, false, None).key()
}

fn with_request(mut state: ChatState) -> ChatState {
    let request = OpenRequest {
        kind: RequestKind::Approval,
        request_id: json!(7),
    };
    state.open_requests.insert("request".to_string(), request);
    state
}

fn with_queue(mut state: ChatState, held: bool) -> ChatState {
    state.queue = vec!["next".to_string(), "after".to_string()];
    state.queue_held = held.then_some(HoldReason::TurnFailed);
    state
}

fn line() -> LinePlace {
    LinePlace {
        segment_id: "segment".to_string(),
        number: 5,
    }
}

fn message() -> Change {
    Change::Message(MessagePiece {
        session_id: "session".to_string(),
        role: Role::Agent,
        agent_message_id: None,
        text: "Done.".to_string(),
        image: None,
        other_content: None,
        extra: serde_json::Map::new(),
    })
}

fn tool(id: &str, starts_call: bool, status: Option<&str>) -> Change {
    Change::ToolCall(tool_change(id, starts_call, status))
}

fn tool_change(id: &str, starts_call: bool, status: Option<&str>) -> ToolCallChange {
    ToolCallChange {
        agent_tool_id: id.to_string(),
        starts_call,
        status: status.map(str::to_string),
        ..ToolCallChange::default()
    }
}

fn update(change: Change) -> Event {
    Event::Update {
        process: PROCESS,
        line: line(),
        changes: vec![change],
    }
}

fn request() -> NewRequest {
    NewRequest {
        kind: RequestKind::Approval,
        session_id: "session".to_string(),
        request_id: json!(9),
        agent_tool_id: None,
        tool_call: None,
        server_call: None,
        message: None,
        options: json!([]),
        extra: serde_json::Map::new(),
    }
}

fn request_received() -> Event {
    Event::RequestReceived {
        process: PROCESS,
        line: line(),
        request: Box::new(request()),
    }
}

fn prompt_ended(stop_reason: Option<&str>, error: Option<&str>) -> Event {
    Event::TurnEnded {
        process: PROCESS,
        line: line(),
        end: PromptEnd {
            stop_reason: stop_reason.map(str::to_string),
            error: error.map(str::to_string),
            ..PromptEnd::default()
        },
    }
}

fn late_turn_ended() -> Event {
    Event::LateTurnEnded {
        process: PROCESS,
        line: line(),
    }
}

fn cancel_turn(id: &str) -> Event {
    Event::CancelAsked(CancelTarget::Turn(id.to_string()))
}

fn cancel_background_work() -> Event {
    Event::CancelAsked(CancelTarget::BackgroundWork)
}

fn chosen() -> Answer {
    Answer::Chosen {
        option_id: "allow".to_string(),
    }
}

fn answered(row_id: &str) -> Event {
    Event::RequestAnswered {
        row_id: row_id.to_string(),
        answer: chosen(),
    }
}

// What came back

fn take(state: &ChatState, event: Event, seconds: i64) -> Step {
    step(state, event, clocks(seconds), &LIMITS).unwrap()
}

fn refused(state: &ChatState, event: Event) -> Refused {
    step(state, event, clocks(1), &LIMITS).unwrap_err()
}

fn changes(step: &Step) -> Vec<Change> {
    let writes = step.effects.iter().filter_map(|effect| match effect {
        Effect::Write(write) => Some(write.changes.clone()),
        _ => None,
    });
    writes.flatten().collect()
}

/// The effects other than writes and reports.
fn actions(step: &Step) -> Vec<Effect> {
    let is_action = |effect: &&Effect| !matches!(effect, Effect::Write(_) | Effect::Report(_));
    step.effects.iter().filter(is_action).cloned().collect()
}

fn closed(step: &Step) -> TurnClose {
    changes(step)
        .into_iter()
        .find_map(|change| match change {
            Change::TurnClosed(close) => Some(close),
            _ => None,
        })
        .unwrap()
}

fn cancel_answer(request_id: i64) -> Effect {
    Effect::SendAnswer {
        kind: RequestKind::Approval,
        request_id: json!(request_id),
        answer: Answer::Cancelled,
    }
}

fn answered_change(row_id: &str, answer: Answer) -> Change {
    Change::RequestAnswered {
        row_id: row_id.to_string(),
        kind: RequestKind::Approval,
        answer,
    }
}

fn assert_cleaned_up(step: &Step) {
    assert_eq!(step.state.phase, Phase::Asleep);
    assert_eq!(step.state.turn, None);
    assert!(step.state.open_requests.is_empty());
    assert!(step.state.tools_left_running.is_empty());
    assert!(step.state.subagents.is_empty());
    assert!(!step.state.scope_busy);
    assert_eq!(step.state.last_tick, None);
    assert!(changes(step).contains(&Change::CutShort));
    assert!(step.effects.contains(&END_SCOPE));
}

// Starting and stopping

#[test]
fn start_asked_while_asleep() {
    let asleep = ChatState {
        process: 2,
        ..ChatState::asleep(Vec::new(), HoldReason::AgentStopped)
    };
    let step = take(&asleep, Event::StartAsked(options()), 4);
    assert_eq!(step.state.process, 3);
    assert_eq!(step.state.phase, Phase::Starting { since: None });
    assert_eq!(
        actions(&step),
        [Effect::StartAgent {
            process: 3,
            options: options()
        }]
    );
    assert_eq!(changes(&step), [Change::LastError(None), no_states()]);
}

#[test]
fn a_start_has_its_whole_time_from_the_first_tick_after_it() {
    let asleep = ChatState::asleep(Vec::new(), HoldReason::AgentStopped);
    let started = take(&asleep, Event::StartAsked(options()), 4).state;
    let ticked = tick(&started, 100, 0, &LIMITS);
    assert_eq!(ticked.effects, []);
    assert_eq!(tick(&ticked.state, 159, 0, &LIMITS).effects, []);
    let step = tick(&ticked.state, 160, 0, &LIMITS);
    assert_eq!(step.state.phase, Phase::Asleep);
}

#[test]
fn start_asked_in_any_other_phase() {
    for state in [
        starting(),
        idle(),
        running(),
        stopping(CancelStep::CancelSent),
    ] {
        let event = Event::StartAsked(options());
        assert_eq!(refused(&state, event), Refused::AlreadyAwake);
    }
}

#[test]
fn agent_ready() {
    let state = with_queue(starting(), false);
    let step = take(&state, Event::AgentReady { process: PROCESS }, 1);
    assert_eq!(
        actions(&step),
        [Effect::SendPrompt {
            turn_id: "next".to_string(),
            handover: None,
        }]
    );
    assert_eq!(step.state.phase, Phase::Running);
}

#[test]
fn agent_ready_with_nothing_to_send() {
    let step = take(&starting(), Event::AgentReady { process: PROCESS }, 1);
    assert_eq!(step.state.phase, Phase::Idle);
    assert_eq!(step.effects, []);
    assert!(!step.state.is_working());
}

#[test]
fn a_start_with_nothing_that_waits_is_no_work_and_fails_without_a_word() {
    let ahead = starting();
    assert_eq!(ahead.report().status, ChatStatus::Idle);
    assert_eq!(
        actions(&take(&ahead, Event::SleepAsked, 1)),
        [Effect::CloseSession, Effect::CloseInput, END_SCOPE]
    );
    let failed = Event::AgentFailed {
        process: PROCESS,
        reason: "No such program.".to_string(),
    };
    let step = take(&ahead, failed, 1);
    assert_cleaned_up(&step);
    assert_eq!(actions(&step), [END_SCOPE]);
    let is_error = |change: &Change| matches!(change, Change::LastError(_));
    assert!(!changes(&step).iter().any(is_error));
}

#[test]
fn agent_failed() {
    let event = Event::AgentFailed {
        process: PROCESS,
        reason: "No such program.".to_string(),
    };
    let step = take(&with_queue(starting(), false), event, 1);
    assert_cleaned_up(&step);
    assert_eq!(step.state.queue_held, Some(HoldReason::StartFailed));
    let reason = Change::LastError(Some("No such program.".to_string()));
    assert!(changes(&step).contains(&reason));
    assert!(actions(&step).contains(&Effect::Alert(Alert::StartFailed)));
}

#[test]
fn sleep_asked_while_idle_and_not_working() {
    let mut state = idle();
    state.tools_left_running.insert(key("old"));
    let step = take(&state, Event::SleepAsked, 1);
    assert_cleaned_up(&step);
    assert_eq!(
        actions(&step),
        [Effect::CloseSession, Effect::CloseInput, END_SCOPE]
    );
}

#[test]
fn sleep_asked_in_any_other_case() {
    let busy = ChatState {
        scope_busy: true,
        ..idle()
    };
    for state in [
        ChatState::asleep(Vec::new(), HoldReason::AgentStopped),
        with_queue(starting(), false),
        running(),
        busy,
    ] {
        assert_eq!(refused(&state, Event::SleepAsked), Refused::NotIdle);
    }
}

#[test]
fn agent_exited() {
    let exited = Event::AgentExited {
        process: PROCESS,
        code: Some(1),
    };
    let state = with_request(with_tool(with_queue(running(), false), "tool"));
    let step = take(&state, exited.clone(), 1);
    assert_cleaned_up(&step);
    assert_eq!(step.state.queue_held, Some(HoldReason::AgentStopped));
    assert_eq!(step.state.queue.len(), 2);
    assert!(actions(&step).contains(&Effect::Alert(Alert::AgentStopped)));

    // While it starts, the exit is why the start failed.
    let step = take(&with_queue(starting(), false), exited, 1);
    assert_cleaned_up(&step);
    let reason = "The agent stopped with exit code 1.".to_string();
    assert!(changes(&step).contains(&Change::LastError(Some(reason))));
}

#[test]
fn agent_exited_while_stopping() {
    let event = Event::AgentExited {
        process: PROCESS,
        code: Some(0),
    };
    let step = take(&stopping(CancelStep::InputClosed), event, 1);
    assert_cleaned_up(&step);
    assert_eq!(closed(&step).status, TurnStatus::Cancelled);
    assert_eq!(closed(&step).cancel_step, Some(CancelStep::InputClosed));
    // The turn is closed before everything still running is cut short.
    assert_eq!(changes(&step).last(), Some(&Change::CutShort));
    assert_eq!(actions(&step), [END_SCOPE]);
}

#[test]
fn an_event_from_an_old_process_or_for_a_sleeping_chat() {
    let old = Event::AgentExited {
        process: PROCESS - 1,
        code: None,
    };
    let step = take(&running(), old, 1);
    assert_eq!(step.state, running());
    assert_eq!(step.effects, []);

    let asleep = ChatState {
        process: PROCESS,
        ..ChatState::asleep(Vec::new(), HoldReason::AgentStopped)
    };
    for event in [
        update(message()),
        Event::ScopeBusyChanged {
            process: PROCESS,
            busy: true,
        },
    ] {
        let step = take(&asleep, event, 1);
        assert_eq!(step.state, asleep);
        assert_eq!(step.effects, []);
    }
}

// Prompts and turns

#[test]
fn prompt_submitted() {
    let submitted = Event::PromptSubmitted {
        prompt_id: "new".to_string(),
        into_turn: false,
    };
    let step = take(&idle(), submitted.clone(), 1);
    assert_eq!(step.state.turn.as_ref().unwrap().id, "new");
    assert_eq!(changes(&step), [Change::TurnOpened(TurnKind::Prompt)]);
    // The prompt is saved as the turn's message before it goes to the agent.
    assert!(matches!(step.effects[0], Effect::Write(_)));
    assert_eq!(
        actions(&step),
        [Effect::SendPrompt {
            turn_id: "new".to_string(),
            handover: None,
        }]
    );

    for state in [
        ChatState::asleep(Vec::new(), HoldReason::AgentStopped),
        running(),
        stopping(CancelStep::CancelSent),
    ] {
        let step = take(&state, submitted.clone(), 1);
        assert_eq!(step.state.queue, ["new"]);
        assert_eq!(step.effects, []);
    }

    // The chat works from here on, because something waits for the start.
    let step = take(&starting(), submitted, 1);
    assert_eq!(step.effects, [Effect::Report(step.state.report())]);
    assert_eq!(step.state.report().status, ChatStatus::Working);
}

#[test]
fn summary_asked() {
    let ask = || Event::SummaryAsked {
        turn_id: "summary".to_string(),
    };
    let sent = Effect::SendPrompt {
        turn_id: "summary".to_string(),
        handover: None,
    };
    for held in [false, true] {
        let waiting = take(&with_queue(starting(), held), ask(), 1);
        assert_eq!(waiting.effects, []);
        let step = take(&waiting.state, Event::AgentReady { process: PROCESS }, 2);
        assert_eq!(actions(&step), std::slice::from_ref(&sent));
        assert_eq!(step.state.queue, waiting.state.queue);

        // The prompts that wait go out after it, unless they are held.
        let ended = take(&step.state, prompt_ended(Some("end_turn"), None), 3);
        assert_eq!(ended.state.turn.is_none(), held);
        assert_eq!(ended.state.queue_held.is_some(), held);
    }
    assert_eq!(actions(&take(&idle(), ask(), 1)), [sent]);
    assert_eq!(refused(&running(), ask()), Refused::NotIdle);
}

#[test]
fn a_prompt_into_a_shared_session_waits_for_a_look_and_each_look_is_for_one() {
    let shared = ChatState {
        is_shared: true,
        ..idle()
    };
    let asked = take(&with_queue(shared, false), Event::QueueReleased, 1);
    assert!(asked.effects.contains(&Effect::CheckSession));
    assert_eq!(asked.state.queue.len(), 2);
    assert_eq!(asked.state.report().status, ChatStatus::Working);

    let clear = Event::SessionClear { process: PROCESS };
    let sent = take(&asked.state, clear, 2);
    assert_eq!(sent.state.queue, ["after"]);
    assert_eq!(sent.state.phase, Phase::Running);
    let next = take(&sent.state, prompt_ended(Some("end_turn"), None), 3);
    assert!(next.effects.contains(&Effect::CheckSession));
    assert_eq!(next.state.queue, ["after"]);

    let taken = Event::SessionTaken { process: PROCESS };
    let held = take(&next.state, taken, 4).state;
    assert_eq!(held.queue, ["after"]);
    assert_eq!(held.queue_held, Some(HoldReason::OpenElsewhere));
    assert_eq!(held.report().status, ChatStatus::Idle);
    let again = take(&held, Event::QueueReleased, 5);
    assert!(again.effects.contains(&Effect::CheckSession));
}

#[test]
fn an_answer_is_held_too_while_another_program_has_the_session() {
    let answer = answer_prompt_id("question");
    let state = ChatState {
        is_shared: true,
        queue: vec![answer.clone()],
        ..starting()
    };
    let taken = Event::SessionTaken { process: PROCESS };
    let held = take(&state, taken, 1).state;
    assert_eq!(held.phase, Phase::Asleep);
    assert_eq!(held.queue, [answer]);
    assert_eq!(held.queue_held, Some(HoldReason::OpenElsewhere));
}

#[test]
fn a_queue_that_is_held_again_gets_the_new_reason() {
    let released = take(&with_queue(starting(), true), Event::QueueReleased, 1);
    let cancelled = Event::QueueHeld(HoldReason::Cancelled);
    let held = take(&released.state, cancelled.clone(), 2);
    assert_eq!(held.state.queue_held, Some(HoldReason::Cancelled));
    let ready = take(&held.state, Event::AgentReady { process: PROCESS }, 3);
    assert_eq!(ready.state.phase, Phase::Idle);
    // With nothing in it there is nothing to hold.
    assert_eq!(take(&idle(), cancelled, 1).state.queue_held, None);
}

#[test]
fn queue_released() {
    let step = take(&with_queue(idle(), true), Event::QueueReleased, 1);
    assert_eq!(step.state.queue_held, None);
    assert_eq!(step.state.turn.as_ref().unwrap().id, "next");
    assert_eq!(step.state.queue, ["after"]);
}

#[test]
fn prompt_removed() {
    let removed = |prompt_id: &str| Event::PromptRemoved {
        prompt_id: prompt_id.to_string(),
    };
    let step = take(&with_queue(idle(), true), removed("next"), 1);
    assert_eq!(step.state.queue, ["after"]);
    assert_eq!(step.state.queue_held, Some(HoldReason::TurnFailed));
    let written = Change::PromptRemoved {
        prompt_id: "next".to_string(),
    };
    assert_eq!(changes(&step), [written]);

    // With nothing left to hold, the next prompt goes out as usual.
    let step = take(&step.state, removed("after"), 2);
    assert_eq!(step.state.queue_held, None);
    assert_eq!(
        refused(&step.state, removed("after")),
        Refused::PromptNotQueued
    );
}

#[test]
fn update_while_running_or_stopping() {
    for mut state in [running(), stopping(CancelStep::CancelSent)] {
        turn(&mut state).stalled = true;
        let mut step = take(&state, update(tool("new", true, None)), 9);
        let Effect::Write(write) = &step.effects[0] else {
            panic!("no write: {:?}", step.effects);
        };
        assert_eq!(write.turn_id.as_deref(), Some("turn"));
        assert_eq!(write.changes[1], Change::TurnStalled(false));
        let turn = turn(&mut step.state);
        assert_eq!(turn.last_update, SteadyTime(9000));
        assert!(!turn.stalled);
        assert!(turn.tools_running.contains_key(&key("new")));
    }

    let state = with_tool(running(), "old");
    for (status, is_running) in [
        (None, true),
        (Some("in_progress"), true),
        (Some("completed"), false),
        (Some("failed"), false),
        (Some("a new word"), false),
    ] {
        let mut step = take(&state, update(tool("old", false, status)), 9);
        let tools = &turn(&mut step.state).tools_running;
        assert_eq!(tools.contains_key(&key("old")), is_running, "{status:?}");
    }
}

#[test]
fn update_while_idle_for_a_tool_call_left_running() {
    let mut state = idle();
    state.tools_left_running.insert(key("old"));
    let step = take(&state, update(tool("old", false, Some("completed"))), 1);
    assert_eq!(step.state, idle());
    assert_eq!(changes(&step).len(), 1);

    let step = take(&state, update(tool("old", false, Some("in_progress"))), 1);
    assert_eq!(step.state, state);

    // An end that comes during a later turn is not that turn's tool call.
    let mut state = running();
    state.tools_left_running.insert(key("old"));
    let mut step = take(&state, update(tool("old", false, Some("completed"))), 1);
    assert!(step.state.tools_left_running.is_empty());
    assert!(turn(&mut step.state).tools_running.is_empty());
}

#[test]
fn an_end_with_the_same_id_in_another_session_is_another_tool_call() {
    let mut end = tool_change("tool", false, Some("completed"));
    end.session_id = "subagent".to_string();
    let mut step = take(
        &with_tool(running(), "tool"),
        update(Change::ToolCall(end)),
        1,
    );
    assert!(
        turn(&mut step.state)
            .tools_running
            .contains_key(&key("tool"))
    );
}

#[test]
fn update_while_idle_that_opens_a_late_turn() {
    for change in [
        message(),
        tool("new", true, Some("pending")),
        // Its messages follow, and they need its row.
        subagent(Some("running")),
        subagent(None),
    ] {
        let step = take(&idle(), update(change.clone()), 1);
        let turn = step.state.turn.as_ref().unwrap();
        assert_eq!(turn.id, line().row_id(Table::Turn));
        assert_eq!(turn.kind, TurnKind::Late);
        assert_eq!(step.state.phase, Phase::Running);
        assert_eq!(changes(&step), [Change::TurnOpened(TurnKind::Late), change]);
    }
}

#[test]
fn news_while_idle_of_a_subagent_that_has_a_row_or_has_ended() {
    let during_turn = take(&running(), update(subagent(Some("running"))), 1);
    let ended = take(&during_turn.state, prompt_ended(Some("end_turn"), None), 2);
    let step = take(&ended.state, update(subagent(Some("running"))), 3);
    assert_eq!(step.state.phase, Phase::Idle);
    let step = take(&idle(), update(subagent(Some("idle"))), 1);
    assert_eq!(step.state.phase, Phase::Idle);
}

#[test]
fn update_with_no_turn() {
    let usage = Change::Usage(UsageChange::default());
    let ended_tool = tool("ended before", false, None);
    for (state, change) in [
        (idle(), usage),
        (idle(), ended_tool),
        (idle(), Change::Commands(Vec::new())),
        (starting(), Change::Options(SessionOptions::default())),
        (starting(), message()),
    ] {
        let step = take(&state, update(change.clone()), 1);
        assert_eq!(step.state, state);
        let write = Write {
            turn_id: None,
            line: Some(line()),
            at: clocks(1).wall.0,
            changes: vec![change],
        };
        assert_eq!(step.effects, [Effect::Write(write)]);
    }
}

#[test]
fn what_a_session_opens_with_is_not_the_users_choice() {
    let chosen = Change::Chosen(ChosenOptions {
        mode: Some("free".to_string()),
        ..ChosenOptions::default()
    });
    let step = take(&starting(), update(chosen.clone()), 1);
    assert_eq!(step.effects, []);
    // The agent may leave a mode by itself later.
    let step = take(&idle(), update(chosen.clone()), 1);
    assert_eq!(changes(&step), [chosen]);
}

#[test]
fn turn_ended_with_end_turn() {
    let state = with_request(with_tool(running(), "background"));
    let event = Event::TurnEnded {
        process: PROCESS,
        line: line(),
        end: PromptEnd {
            stop_reason: Some("end_turn".to_string()),
            tokens: Some(json!({ "totalTokens": 12 })),
            ..PromptEnd::default()
        },
    };
    let step = take(&state, event, 1);
    assert_eq!(step.state.phase, Phase::Idle);
    assert_eq!(step.state.turn, None);
    assert!(step.state.open_requests.is_empty());
    assert!(step.state.tools_left_running.contains(&key("background")));
    assert_eq!(closed(&step).status, TurnStatus::Ended);
    let changes = changes(&step);
    assert!(matches!(&changes[0], Change::Usage(usage) if usage.tokens.is_some()));
    assert!(changes.contains(&answered_change("request", Answer::Cancelled)));
    // The agent waits for an answer to each of its requests, whatever became of the turn.
    assert_eq!(
        actions(&step),
        [
            cancel_answer(7),
            Effect::Alert(Alert::TurnEnded(TurnStatus::Ended))
        ]
    );

    let step = take(
        &with_queue(running(), false),
        prompt_ended(Some("end_turn"), None),
        1,
    );
    assert_eq!(step.state.turn.as_ref().unwrap().id, "next");
}

#[test]
fn turn_ended_with_any_other_stop_reason() {
    for (stop_reason, error) in [
        (Some("refusal"), None),
        (Some("a new word"), None),
        (None, Some("You have reached your limit.")),
    ] {
        let state = with_queue(running(), false);
        let step = take(&state, prompt_ended(stop_reason, error), 1);
        assert_eq!(step.state.phase, Phase::Idle);
        assert_eq!(step.state.queue_held, Some(HoldReason::TurnFailed));
        let close = closed(&step);
        assert_eq!(close.status, TurnStatus::Failed);
        assert_eq!(close.stop_reason.as_deref(), stop_reason);
        assert_eq!(close.error.as_deref(), error);
        assert_eq!(
            actions(&step),
            [Effect::Alert(Alert::TurnEnded(TurnStatus::Failed))]
        );
    }
}

/// An agent may stop its turn when the user refuses a tool call. Nothing has failed.
#[test]
fn turn_ended_as_cancelled_when_no_cancel_was_asked() {
    let state = with_queue(running(), false);
    let step = take(&state, prompt_ended(Some("cancelled"), None), 1);
    assert_eq!(closed(&step).status, TurnStatus::Ended);
    assert_eq!(closed(&step).stop_reason.as_deref(), Some("cancelled"));
    assert_eq!(closed(&step).cancel_step, None);
    assert_eq!(
        actions(&step)[0],
        Effect::Alert(Alert::TurnEnded(TurnStatus::Ended))
    );
    assert_eq!(step.state.turn.unwrap().id, "next");
}

#[test]
fn late_turn_ended_while_running() {
    let step = take(&running_late(), late_turn_ended(), 1);
    assert_eq!(step.state.phase, Phase::Idle);
    assert_eq!(closed(&step).status, TurnStatus::Ended);
    assert_eq!(
        actions(&step),
        [Effect::Alert(Alert::TurnEnded(TurnStatus::Ended))]
    );
}

#[test]
fn an_end_that_is_not_the_open_turns_own() {
    let cancelled_prompt = stopping(CancelStep::CancelSent);
    for (state, event) in [
        (running(), late_turn_ended()),
        (cancelled_prompt, late_turn_ended()),
        (running_late(), prompt_ended(Some("end_turn"), None)),
        (idle(), prompt_ended(Some("end_turn"), None)),
        (idle(), late_turn_ended()),
    ] {
        let step = take(&state, event, 1);
        assert_eq!(step.state, state);
        assert_eq!(step.effects, []);
    }
}

#[test]
fn turn_ended_while_stopping() {
    let late = ChatState {
        phase: stopping(CancelStep::CancelSent).phase,
        ..running_late()
    };
    for (state, event) in [
        (
            stopping(CancelStep::CancelSent),
            prompt_ended(Some("end_turn"), None),
        ),
        (
            stopping(CancelStep::CancelSent),
            prompt_ended(Some("cancelled"), None),
        ),
        (late, late_turn_ended()),
    ] {
        let step = take(&with_queue(state, false), event, 1);
        assert_eq!(step.state.phase, Phase::Idle);
        assert_eq!(step.state.queue_held, Some(HoldReason::Cancelled));
        assert_eq!(closed(&step).status, TurnStatus::Cancelled);
        assert_eq!(closed(&step).cancel_step, Some(CancelStep::CancelSent));
        assert_eq!(actions(&step), []);
    }
}

/// A cancel stops the tool calls too, and an agent may say nothing more about them.
#[test]
fn a_cancelled_turn_leaves_no_tool_call_running() {
    let state = with_tool(stopping(CancelStep::CancelSent), "tool");
    let step = take(&state, prompt_ended(Some("cancelled"), None), 1);
    assert!(step.state.tools_left_running.is_empty());
    assert!(changes(&step).contains(&Change::ToolCallCancelled(key("tool"))));
}

/// The chat's row tells the interface what a prompt waits for, from the moment it is typed.
#[test]
fn a_prompt_that_comes_during_a_cancel_waits_with_a_reason() {
    let cancelled = take(&running(), cancel_turn("turn"), 1).state;
    let submitted = Event::PromptSubmitted {
        prompt_id: "new".to_string(),
        into_turn: false,
    };
    let waiting = take(&cancelled, submitted, 2).state;
    assert_eq!(waiting.report().status, ChatStatus::Stopping);
    let ended = take(&waiting, prompt_ended(Some("cancelled"), None), 3);
    assert_eq!(ended.state.queue, ["new"]);
    let report = Report {
        is_asleep: false,
        is_working: false,
        is_waiting: false,
        status: ChatStatus::Idle,
        queue_held: Some(HoldReason::Cancelled),
    };
    assert_eq!(ended.effects.last(), Some(&Effect::Report(report)));
}

// Requests

#[test]
fn request_received_while_running() {
    let step = take(&running(), request_received(), 1);
    let row_id = line().row_id(Table::Approval);
    assert_eq!(step.state.open_requests[&row_id].request_id, json!(9));
    assert_eq!(changes(&step), [Change::RequestOpened(Box::new(request()))]);
    assert_eq!(
        actions(&step),
        [Effect::Alert(Alert::AnswerNeeded(RequestKind::Approval))]
    );
}

#[test]
fn only_the_wait_for_subagents_is_allowed_without_the_user() {
    let own_wait = ServerCall {
        server: SERVER_NAME.to_string(),
        tool: WAIT_TOOL.to_string(),
    };
    let options = json!([
        { "optionId": "always", "kind": "allow_always" },
        { "optionId": "once", "kind": "allow_once" },
    ]);
    let receive = |server_call: &ServerCall, options: &Value, limits: &Limits| {
        let event = Event::RequestReceived {
            process: PROCESS,
            line: line(),
            request: Box::new(NewRequest {
                server_call: Some(server_call.clone()),
                options: options.clone(),
                ..request()
            }),
        };
        step(&running(), event, clocks(1), limits).unwrap()
    };
    let allows = Limits {
        allows_own_wait: true,
        ..LIMITS
    };

    let allowed = receive(&own_wait, &options, &allows);
    assert!(allowed.state.open_requests.is_empty());
    let once = Answer::Chosen {
        option_id: "once".to_string(),
    };
    let answer = Effect::SendAnswer {
        kind: RequestKind::Approval,
        request_id: json!(9),
        answer: once.clone(),
    };
    assert_eq!(actions(&allowed), [answer]);
    let row_id = line().row_id(Table::Approval);
    let changes = changes(&allowed);
    assert_eq!(changes[1], answered_change(&row_id, once));
    let Change::RequestOpened(opened) = &changes[0] else {
        panic!("not a request: {changes:?}");
    };
    assert_eq!(opened.extra[ALLOWED_BY], SERVER_NAME);

    let named = |server: &str, tool: &str| ServerCall {
        server: server.to_string(),
        tool: tool.to_string(),
    };
    let never_once = json!([{ "optionId": "always", "kind": "allow_always" }]);
    for asks in [
        receive(&named(SERVER_NAME, START_TOOL), &options, &allows),
        receive(
            &named(SERVER_NAME, "wait_for_subagents_too"),
            &options,
            &allows,
        ),
        receive(&named("jdesk2", WAIT_TOOL), &options, &allows),
        receive(&own_wait, &never_once, &allows),
        receive(&own_wait, &options, &LIMITS),
    ] {
        assert_eq!(asks.state.open_requests.len(), 1);
        assert_eq!(
            actions(&asks),
            [Effect::Alert(Alert::AnswerNeeded(RequestKind::Approval))]
        );
    }
}

#[test]
fn request_received_while_idle() {
    let step = take(&idle(), request_received(), 1);
    assert_eq!(step.state.turn.as_ref().unwrap().kind, TurnKind::Late);
    assert_eq!(step.state.open_requests.len(), 1);
    assert_eq!(
        changes(&step),
        [
            Change::TurnOpened(TurnKind::Late),
            Change::RequestOpened(Box::new(request()))
        ]
    );
}

#[test]
fn request_received_while_stopping() {
    let state = stopping(CancelStep::CancelSent);
    let step = take(&state, request_received(), 1);
    assert!(step.state.open_requests.is_empty());
    assert_eq!(actions(&step), [cancel_answer(9)]);
    let row_id = line().row_id(Table::Approval);
    assert_eq!(
        changes(&step),
        [
            Change::RequestOpened(Box::new(request())),
            answered_change(&row_id, Answer::Cancelled)
        ]
    );
}

#[test]
fn request_received_while_starting() {
    let step = take(&starting(), request_received(), 1);
    assert_eq!(step.state, starting());
    assert_eq!(step.effects, [cancel_answer(9)]);
}

#[test]
fn request_answered_while_its_row_is_open() {
    let step = take(&with_request(running()), answered("request"), 8);
    assert!(step.state.open_requests.is_empty());
    assert_eq!(
        actions(&step),
        [Effect::SendAnswer {
            kind: RequestKind::Approval,
            request_id: json!(7),
            answer: chosen(),
        }]
    );
    assert_eq!(changes(&step), [answered_change("request", chosen())]);
    let last_update = step.state.turn.unwrap().last_update;
    assert_eq!(last_update, SteadyTime(8000));
}

#[test]
fn request_answered_when_its_row_is_not_open() {
    let first = take(&with_request(running()), answered("request"), 1);
    assert_eq!(
        refused(&first.state, answered("request")),
        Refused::RequestNotOpen
    );
}

#[test]
fn request_answered_with_the_other_kind_of_answer() {
    let event = Event::RequestAnswered {
        row_id: "request".to_string(),
        answer: Answer::Declined,
    };
    assert_eq!(
        refused(&with_request(running()), event),
        Refused::AnswerDoesNotFit
    );
}

// Scope

#[test]
fn scope_becomes_busy_and_stops() {
    let busy = |busy| Event::ScopeBusyChanged {
        process: PROCESS,
        busy,
    };
    let step = take(&idle(), busy(true), 1);
    assert!(step.state.is_working());
    assert_eq!(step.effects, [Effect::Report(step.state.report())]);

    let mut state = step.state;
    state.tools_left_running.insert(key("background"));
    let step = take(&state, busy(false), 2);
    assert!(!step.state.scope_busy);
    assert!(step.state.tools_left_running.is_empty());
    assert_eq!(
        actions(&step),
        [Effect::Alert(Alert::BackgroundCommandEnded)]
    );
    assert_eq!(actions(&take(&step.state, busy(false), 3)), []);

    let state = ChatState {
        scope_busy: true,
        ..running()
    };
    let step = take(&state, busy(false), 1);
    assert!(!step.state.scope_busy);
    assert_eq!(step.effects, []);
}

// Time

/// A tick after `steady` seconds, with the wall clock ahead by `asleep` more.
fn tick(state: &ChatState, steady: i64, asleep: i64, limits: &Limits) -> Step {
    let mut now = clocks(steady);
    now.wall.0 += asleep * 1000;
    let step = step(state, Event::Tick, now, limits).unwrap();
    if step.state.phase != Phase::Asleep {
        assert_eq!(step.state.last_tick, Some(now));
    }
    step
}

#[test]
fn tick_after_the_pc_slept() {
    let steady = 1000;
    let mut step = tick(&running(), steady, 61, &LIMITS);
    assert_eq!(step.state.phase, Phase::Running);
    assert_eq!(turn(&mut step.state).last_update, SteadyTime(steady * 1000));
    assert_eq!(changes(&step), [Change::TurnSlept]);
    assert_eq!(actions(&step), []);

    let step = tick(&starting(), steady, 61, &LIMITS);
    assert!(
        matches!(step.state.phase, Phase::Starting { since } if since == Some(SteadyTime(steady * 1000)))
    );
    let step = tick(&stopping(CancelStep::CancelSent), steady, 61, &LIMITS);
    assert!(
        matches!(step.state.phase, Phase::Stopping { since, .. } if since == SteadyTime(steady * 1000))
    );

    // A minute is a correction of the clock. So is a step back.
    for asleep in [60, -500] {
        assert_eq!(tick(&running(), 1, asleep, &LIMITS).effects, []);
    }
}

#[test]
fn sleep_of_the_pc_while_the_chat_was_asleep_is_not_its_turns() {
    let asleep = take(&idle(), Event::SleepAsked, 1).state;
    assert_eq!(tick(&asleep, 2, 0, &LIMITS).state, asleep);
    let mut woken = clocks(10);
    woken.wall.0 += 3_600_000;
    let started = step(&asleep, Event::StartAsked(options()), woken, &LIMITS).unwrap();
    assert_eq!(tick(&started.state, 11, 3600, &LIMITS).effects, []);
    // A sleep between the start and the first tick counts.
    let mut slept = tick(&started.state, 1000, 3661, &LIMITS);
    assert!(matches!(
        slept.state.phase,
        Phase::Starting { since } if since == Some(SteadyTime(1_000_000))
    ));
    slept = tick(&slept.state, 1059, 3661, &LIMITS);
    assert!(matches!(slept.state.phase, Phase::Starting { .. }));
}

#[test]
fn tick_when_a_cancel_was_ignored() {
    let state = stopping(CancelStep::CancelSent);
    assert_eq!(tick(&state, 9, 0, &LIMITS).effects, []);
    let step = tick(&state, 10, 0, &LIMITS);
    assert_eq!(step.effects, [Effect::CloseInput]);
    assert_eq!(
        step.state.phase,
        Phase::Stopping {
            step: CancelStep::InputClosed,
            since: SteadyTime(10_000)
        }
    );
}

/// No reply and no mark will ever say that such a turn has ended.
#[test]
fn tick_after_a_cancel_of_a_late_turn_that_gets_no_end_mark() {
    let state = ChatState {
        phase: stopping(CancelStep::CancelSent).phase,
        ..running_late()
    };
    assert_eq!(tick(&state, 9, 0, &UNMARKED).effects, []);
    let step = tick(&state, 10, 0, &UNMARKED);
    assert_eq!(step.state.phase, Phase::Idle);
    assert_eq!(closed(&step).status, TurnStatus::Cancelled);
    assert_eq!(closed(&step).cancel_step, Some(CancelStep::CancelSent));
    assert_eq!(actions(&step), []);

    let still_works = with_tool(state.clone(), "tool");
    for (state, limits) in [(&still_works, &UNMARKED), (&state, &LIMITS)] {
        assert_eq!(tick(state, 10, 0, limits).effects, [Effect::CloseInput]);
    }
}

#[test]
fn tick_when_closing_the_input_did_nothing() {
    let state = stopping(CancelStep::InputClosed);
    assert_eq!(tick(&state, 4, 0, &LIMITS).effects, []);
    let step = tick(&state, 5, 0, &LIMITS);
    assert_cleaned_up(&step);
    assert_eq!(closed(&step).cancel_step, Some(CancelStep::InputClosed));
}

#[test]
fn tick_when_a_start_takes_too_long() {
    let state = with_queue(starting(), false);
    assert_eq!(tick(&state, 59, 0, &LIMITS).effects, []);
    let step = tick(&state, 60, 0, &LIMITS);
    assert_cleaned_up(&step);
    assert!(actions(&step).contains(&Effect::Alert(Alert::StartFailed)));
}

#[test]
fn tick_when_a_late_turn_is_silent() {
    let step = tick(&running_late(), 10, 0, &UNMARKED);
    assert_eq!(step.state.phase, Phase::Idle);
    assert_eq!(closed(&step).status, TurnStatus::Ended);

    assert_eq!(tick(&running_late(), 9, 0, &UNMARKED).effects, []);
    assert_eq!(tick(&running_late(), 10, 0, &LIMITS).effects, []);
    assert_eq!(tick(&running(), 10, 0, &UNMARKED).effects, []);
    for state in [
        with_tool(running_late(), "tool"),
        with_request(running_late()),
    ] {
        assert_eq!(tick(&state, 10, 0, &UNMARKED).effects, []);
    }
}

#[test]
fn tick_when_a_turn_stalls() {
    assert_eq!(tick(&running(), 299, 0, &LIMITS).effects, []);
    let step = tick(&running(), 300, 0, &LIMITS);
    assert_eq!(changes(&step), [Change::TurnStalled(true)]);
    assert_eq!(actions(&step), [Effect::Alert(Alert::TurnStalled)]);
    assert_eq!(step.state.phase, Phase::Running);
    assert_eq!(tick(&step.state, 301, 0, &LIMITS).effects, []);

    for state in [with_tool(running(), "tool"), with_request(running())] {
        assert_eq!(tick(&state, 300, 0, &LIMITS).effects, []);
    }
}

/// A late turn that never ended would keep the queue waiting for good.
#[test]
fn tick_when_a_late_turn_has_no_news_for_the_stall_time() {
    for limits in [&LIMITS, &UNMARKED] {
        let state = with_queue(with_tool(running_late(), "tool"), false);
        assert_eq!(tick(&state, 299, 0, limits).effects, []);
        let step = tick(&state, 300, 0, limits);
        assert_eq!(closed(&step).status, TurnStatus::Ended);
        assert!(step.state.tools_left_running.contains(&key("tool")));
        assert_eq!(step.state.turn.unwrap().id, "next");
    }
    let asks = with_request(running_late());
    assert_eq!(tick(&asks, 300, 0, &LIMITS).effects, []);
}

#[test]
fn tick_when_a_tool_call_runs_long() {
    let state = with_tool(running(), "tool");
    assert_eq!(tick(&state, 899, 0, &LIMITS).effects, []);
    let step = tick(&state, 900, 0, &LIMITS);
    let marked = Change::ToolCallLongRunning(key("tool"));
    assert_eq!(changes(&step), [marked]);
    assert_eq!(tick(&step.state, 901, 0, &LIMITS).effects, []);
}

// Cancel

#[test]
fn cancel_asked_while_running() {
    let step = take(&with_request(running()), cancel_turn("turn"), 6);
    assert_eq!(actions(&step), [cancel_answer(7), Effect::SendCancel]);
    assert_eq!(
        changes(&step),
        [answered_change("request", Answer::Cancelled)]
    );
    assert!(step.state.open_requests.is_empty());
    assert_eq!(
        step.state.phase,
        Phase::Stopping {
            step: CancelStep::CancelSent,
            since: SteadyTime(6000)
        }
    );
}

#[test]
fn cancel_asked_while_idle_with_a_busy_scope() {
    let state = ChatState {
        scope_busy: true,
        ..idle()
    };
    let step = take(&state, cancel_background_work(), 1);
    assert_cleaned_up(&step);
    assert_eq!(actions(&step), [END_SCOPE]);
}

#[test]
fn cancel_asked_for_work_that_has_ended() {
    let busy = ChatState {
        scope_busy: true,
        ..idle()
    };
    let mut running_and_busy = running();
    running_and_busy.scope_busy = true;
    for (state, event) in [
        // The turn ended just before the cancel came, and a prompt from the queue followed it.
        (running(), cancel_turn("turn before")),
        (busy, cancel_turn("turn before")),
        (running_and_busy, cancel_background_work()),
        (idle(), cancel_background_work()),
        (
            ChatState::asleep(Vec::new(), HoldReason::AgentStopped),
            cancel_turn("turn"),
        ),
        (starting(), cancel_background_work()),
        (stopping(CancelStep::CancelSent), cancel_turn("turn")),
    ] {
        assert_eq!(refused(&state, event), Refused::NothingToCancel);
    }
}

// Start-up

#[test]
fn prompts_left_by_an_earlier_run_wait_for_the_user() {
    let asleep = ChatState::asleep(vec!["left".to_string()], HoldReason::AgentStopped);
    let started = take(&asleep, Event::StartAsked(options()), 1);
    let ready = take(&started.state, Event::AgentReady { process: 1 }, 2);
    assert_eq!(ready.state.phase, Phase::Idle);
    assert_eq!(ready.state.queue, ["left"]);
}

// Any order of events

fn any_status() -> impl Strategy<Value = Option<&'static str>> {
    prop_oneof![
        Just(None),
        Just(Some("pending")),
        Just(Some("completed")),
        Just(Some("odd")),
    ]
}

/// The kinds of change that an update can carry, on two tool calls.
fn any_change() -> impl Strategy<Value = Change> {
    prop_oneof![
        Just(message()),
        Just(Change::Usage(UsageChange::default())),
        any_status().prop_map(subagent),
        (any::<bool>(), any::<bool>(), any_status()).prop_map(|(first, starts, status)| tool(
            if first { "a" } else { "b" },
            starts,
            status
        )),
    ]
}

/// An event with a place for the process number, which is filled in from the state it meets.
fn standing_question() -> Change {
    Change::QuestionStands(StandingQuestion {
        session_id: "session".to_string(),
        agent_tool_id: "call".to_string(),
        message: "Which bed first?".to_string(),
        form: json!({}),
    })
}

fn filled() -> Answer {
    Answer::Filled {
        values: serde_json::Map::from_iter([("question_0".to_string(), json!("North"))]),
    }
}

/// The ID of the row that `standing_question` gets on `line()`.
fn question_id() -> String {
    line().row_id(Table::Question)
}

fn question_answered(answer: Answer) -> Event {
    let row_id = question_id();
    Event::RequestAnswered { row_id, answer }
}

fn with_question(mut state: ChatState) -> ChatState {
    state.standing_questions.insert(question_id());
    state
}

fn closes_question(answer: Answer) -> Change {
    Change::RequestAnswered {
        row_id: question_id(),
        kind: RequestKind::Question,
        answer,
    }
}

fn sent_turns(step: &Step) -> Vec<String> {
    let turns = step.effects.iter().filter_map(|effect| match effect {
        Effect::SendPrompt { turn_id, .. } => Some(turn_id.clone()),
        _ => None,
    });
    turns.collect()
}

#[test]
fn a_question_stands_after_its_turn_and_through_a_sleep() {
    let asked = take(&running(), update(standing_question()), 1);
    assert_eq!(
        actions(&asked),
        [Effect::Alert(Alert::AnswerNeeded(RequestKind::Question))]
    );
    let ended = take(&asked.state, prompt_ended(Some("end_turn"), None), 2);
    assert_eq!(ended.state.phase, Phase::Idle);
    assert_eq!(ended.state.report().status, ChatStatus::Question);
    assert!(!ended.state.is_working());
    let asleep = take(&ended.state, Event::SleepAsked, 3).state;
    assert_eq!(asleep.report().status, ChatStatus::Question);

    // The agent of a turn that is cut short takes no question with it either.
    let exited = Event::AgentExited {
        process: PROCESS,
        code: None,
    };
    let cut_short = take(&asked.state, exited, 2).state;
    assert_eq!(cut_short.standing_questions, asleep.standing_questions);
}

#[test]
fn an_answer_goes_out_first_and_a_held_queue_stays_held() {
    let state = with_question(with_queue(idle(), true));
    let step = take(&state, question_answered(filled()), 1);
    let answer_id = answer_prompt_id(&question_id());
    assert_eq!(sent_turns(&step), [answer_id.as_str()]);
    assert_eq!(
        changes(&step),
        [
            closes_question(filled()),
            Change::TurnOpened(TurnKind::Answer)
        ]
    );
    let ended = take(&step.state, prompt_ended(Some("end_turn"), None), 2);
    assert_eq!(sent_turns(&ended), Vec::<String>::new());
    assert_eq!(ended.state.queue, ["next", "after"]);
    assert_eq!(ended.state.queue_held, Some(HoldReason::TurnFailed));
}

#[test]
fn an_answer_given_while_the_turn_runs_waits_for_its_end() {
    let state = with_question(with_queue(running(), false));
    let step = take(&state, question_answered(filled()), 1);
    assert_eq!(sent_turns(&step), Vec::<String>::new());
    assert_eq!(step.state.report().status, ChatStatus::Working);
    let ended = take(&step.state, prompt_ended(None, Some("Plan limit")), 2);
    assert_eq!(sent_turns(&ended), [answer_prompt_id(&question_id())]);
    assert_eq!(ended.state.queue_held, Some(HoldReason::TurnFailed));
}

#[test]
fn a_prompt_a_decline_or_a_cancel_closes_a_question_and_sends_nothing_for_it() {
    let submitted = Event::PromptSubmitted {
        prompt_id: "typed".to_string(),
        into_turn: false,
    };
    let step = take(&with_question(idle()), submitted, 1);
    assert_eq!(sent_turns(&step), ["typed"]);
    assert_eq!(changes(&step)[0], closes_question(Answer::Cancelled));
    assert!(step.state.standing_questions.is_empty());

    let asleep = ChatState {
        standing_questions: BTreeSet::from([question_id()]),
        ..ChatState::asleep(Vec::new(), HoldReason::AgentStopped)
    };
    for state in [with_question(idle()), asleep] {
        for event in [
            question_answered(Answer::Declined),
            cancel_background_work(),
        ] {
            let step = take(&state, event, 1);
            assert_eq!(changes(&step), [closes_question(Answer::Cancelled)]);
            assert_eq!(actions(&step), []);
            assert_eq!(step.state.report().status, ChatStatus::Idle);
        }
    }
    assert_eq!(
        refused(&with_question(idle()), question_answered(chosen())),
        Refused::AnswerDoesNotFit
    );
}

#[test]
fn a_cancel_of_the_turn_that_asked_takes_the_answer_back() {
    let mut state = with_question(running());
    state.queue = vec![answer_prompt_id("other"), "typed".to_string()];
    let stopping = take(&state, cancel_turn("turn"), 1).state;
    let step = take(&stopping, prompt_ended(Some("cancelled"), None), 2);
    assert_eq!(sent_turns(&step), Vec::<String>::new());
    assert_eq!(step.state.queue, ["typed"]);
    assert!(changes(&step).contains(&closes_question(Answer::Cancelled)));
    let prompt_id = answer_prompt_id("other");
    assert!(changes(&step).contains(&Change::PromptRemoved { prompt_id }));
}

// A message for the turn that runs

fn sends(state: &ChatState, prompt_id: &str, limits: &Limits) -> Step {
    let event = Event::PromptSubmitted {
        prompt_id: prompt_id.to_string(),
        into_turn: true,
    };
    step(state, event, clocks(1), limits).unwrap()
}

fn answers(prompt_id: &str, is_accepted: bool) -> Event {
    Event::MessageAnswered {
        process: PROCESS,
        line: line(),
        prompt_id: prompt_id.to_string(),
        is_accepted,
    }
}

/// A turn whose agent writes the message `a-1` and has accepted the message `b`.
fn accepted(limits: &Limits) -> ChatState {
    let state = take(&running(), update(says_as("a-1")), 1).state;
    let state = sends(&state, "b", limits).state;
    take(&state, answers("b", true), 1).state
}

fn says_as(agent_message_id: &str) -> Change {
    let Change::Message(piece) = message() else {
        unreachable!();
    };
    Change::Message(MessagePiece {
        agent_message_id: Some(agent_message_id.to_string()),
        ..piece
    })
}

fn went_in(prompt_id: &str) -> Change {
    Change::PromptWentIn {
        prompt_id: prompt_id.to_string(),
    }
}

fn waits_again(prompt_id: &str) -> Change {
    Change::PromptGoesIn {
        prompt_id: prompt_id.to_string(),
        goes_in: false,
    }
}

#[test]
fn a_message_goes_to_the_turn_only_when_one_runs_and_the_agent_takes_it() {
    let handed_over = Effect::SendIntoTurn {
        prompt_id: "b".to_string(),
    };
    let step = sends(&running(), "b", &TAKING);
    assert!(step.effects.contains(&handed_over));
    assert_eq!(step.state.queue, ["b"]);

    for (state, limits) in [
        (running(), &LIMITS),
        (stopping(CancelStep::CancelSent), &TAKING),
        (idle(), &TAKING),
    ] {
        let step = sends(&state, "b", limits);
        assert!(!step.effects.contains(&handed_over));
        assert!(step.state.going_in.is_empty());
    }
}

#[test]
fn an_accepted_message_stands_before_the_next_step_of_the_agent() {
    let state = accepted(&TAKING);
    // The agent goes on with what it was at.
    let step = take(&state, update(says_as("a-1")), 2);
    assert!(!changes(&step).contains(&went_in("b")));
    let step = take(&step.state, update(tool("t", true, Some("in_progress"))), 2);
    assert!(!changes(&step).contains(&went_in("b")));
    let step = take(&step.state, update(tool("t", false, Some("completed"))), 2);
    assert!(!changes(&step).contains(&went_in("b")));
    let step = take(&step.state, update(tool("u", true, None)), 2);
    assert_eq!(changes(&step)[0], went_in("b"));
    assert!(step.state.queue.is_empty());

    let step = take(&state, update(says_as("a-2")), 2);
    assert_eq!(changes(&step)[0], went_in("b"));
}

#[test]
fn a_subagents_news_is_no_step_of_the_agent() {
    let mut state = accepted(&TAKING);
    state.subagents.insert("session".to_string());
    let step = take(&state, update(says_as("a-2")), 2);
    assert!(!changes(&step).contains(&went_in("b")));
}

#[test]
fn a_turn_that_ends_well_has_taken_the_message_and_any_other_leaves_it_in_the_queue() {
    let step = take(&accepted(&TAKING), prompt_ended(Some("end_turn"), None), 2);
    assert_eq!(changes(&step)[0], went_in("b"));
    assert_eq!(sent_turns(&step), Vec::<String>::new());

    let step = take(
        &accepted(&TAKING),
        prompt_ended(None, Some("Overloaded")),
        2,
    );
    assert_eq!(changes(&step)[0], waits_again("b"));
    assert_eq!(step.state.queue, ["b"]);
    assert_eq!(step.state.queue_held, Some(HoldReason::TurnFailed));

    // The agent ends its turn so when the user refuses an approval, and drops what it has not taken.
    let step = take(&accepted(&TAKING), prompt_ended(Some("cancelled"), None), 2);
    assert_eq!(changes(&step)[0], waits_again("b"));
    assert_eq!(sent_turns(&step), ["b"]);

    let state = take(&accepted(&TAKING), cancel_turn("turn"), 2).state;
    let step = take(&state, prompt_ended(Some("cancelled"), None), 3);
    assert_eq!(step.state.queue, ["b"]);
    assert_eq!(step.state.queue_held, Some(HoldReason::Cancelled));

    let exited = Event::AgentExited {
        process: PROCESS,
        code: Some(1),
    };
    let step = take(&accepted(&TAKING), exited, 2);
    assert!(changes(&step).contains(&waits_again("b")));
    assert_eq!(step.state.queue_held, Some(HoldReason::AgentStopped));
}

#[test]
fn a_turn_that_ends_before_the_answer_sends_nothing_until_the_answer_is_there() {
    let state = sends(&running(), "b", &TAKING).state;
    let step = take(&state, prompt_ended(Some("end_turn"), None), 2);
    assert_eq!(sent_turns(&step), Vec::<String>::new());
    let ended = step.state;

    let step = take(&ended, answers("b", false), 3);
    assert_eq!(sent_turns(&step), ["b"]);

    let step = take(&ended, answers("b", true), 3);
    assert_eq!(sent_turns(&step), Vec::<String>::new());
    let Effect::Write(write) = &step.effects[0] else {
        panic!("no write: {:?}", step.effects);
    };
    assert_eq!(write.turn_id.as_deref(), Some("turn"));
    assert_eq!(write.changes, [went_in("b")]);

    let step = take(&ended, Event::Tick, 11);
    assert_eq!(step.state.queue_held, None);
    let step = take(&step.state, Event::Tick, 12);
    assert_eq!(step.state.queue_held, Some(HoldReason::TurnFailed));
    let late = take(&step.state, answers("b", true), 13);
    assert_eq!(late.state.queue, ["b"]);
}

#[test]
fn an_answer_goes_out_when_the_agent_never_says_whether_it_took_a_message() {
    let state = with_question(running());
    let state = take(&state, question_answered(filled()), 1).state;
    let state = sends(&state, "b", &TAKING).state;
    let ended = take(&state, prompt_ended(Some("end_turn"), None), 2);
    assert_eq!(sent_turns(&ended), Vec::<String>::new());

    let step = take(&ended.state, Event::Tick, 12);
    assert_eq!(sent_turns(&step), [answer_prompt_id(&question_id())]);
    assert_eq!(step.state.queue, ["b"]);
    assert_eq!(step.state.queue_held, Some(HoldReason::TurnFailed));
}

#[test]
fn a_refused_message_waits_for_the_end_of_the_turn() {
    let state = sends(&running(), "b", &TAKING).state;
    for event in [
        answers("b", false),
        Event::MessageNotSent {
            prompt_id: "b".to_string(),
        },
    ] {
        let step = take(&state, event, 1);
        assert_eq!(changes(&step), [waits_again("b")]);
        let step = take(&step.state, prompt_ended(Some("end_turn"), None), 2);
        assert_eq!(sent_turns(&step), ["b"]);
    }
}

#[test]
fn a_message_sent_while_a_request_is_open_waits_for_the_end_of_the_work_when_the_agent_keeps_it() {
    let keeping = Limits {
        keeps_messages_for_requests: true,
        ..TAKING
    };
    let next_step = |limits: &Limits| {
        let state = sends(&with_request(running()), "b", limits).state;
        let state = take(&state, answers("b", true), 1).state;
        let state = take(&state, update(says_as("a-1")), 2).state;
        take(&state, update(says_as("a-2")), 2)
    };
    assert_eq!(changes(&next_step(&TAKING))[0], went_in("b"));

    let step = next_step(&keeping);
    assert!(!changes(&step).contains(&went_in("b")));
    let state = take(&step.state, late_turn_ended(), 3).state;
    let step = take(&state, update(says_as("a-3")), 3);
    assert_eq!(changes(&step)[0], went_in("b"));
}

#[test]
fn a_message_on_its_way_can_not_be_taken_out_of_the_queue() {
    let state = sends(&running(), "b", &TAKING).state;
    let prompt_id = "b".to_string();
    let event = Event::PromptRemoved { prompt_id };
    assert_eq!(refused(&state, event), Refused::PromptNotQueued);
}

fn any_event() -> impl Strategy<Value = Event> {
    let process = 0u32;
    prop_oneof![
        3 => Just(Event::StartAsked(options())),
        1 => Just(Event::SleepAsked),
        2 => any::<bool>().prop_map(move |busy| Event::ScopeBusyChanged { process, busy }),
        6 => Just(Event::Tick),
        4 => Just(Event::AgentReady { process }),
        1 => Just(Event::AgentFailed { process, reason: String::new() }),
        1 => Just(Event::AgentExited { process, code: None }),
        6 => any_change().prop_map(move |change| Event::Update { process, line: line(), changes: vec![change] }),
        3 => (0i64..4).prop_map(move |number| Event::RequestReceived {
            process,
            line: LinePlace { number, ..line() },
            request: Box::new(request()),
        }),
        3 => prop_oneof![Just("end_turn"), Just("refusal")].prop_map(move |reason| Event::TurnEnded {
            process,
            line: line(),
            end: PromptEnd { stop_reason: Some(reason.to_string()), ..PromptEnd::default() },
        }),
        2 => Just(Event::LateTurnEnded { process, line: line() }),
        3 => any::<bool>().prop_map(|into_turn| Event::PromptSubmitted { prompt_id: String::new(), into_turn }),
        3 => any::<bool>().prop_map(move |is_accepted| Event::MessageAnswered {
            process,
            line: line(),
            prompt_id: String::new(),
            is_accepted,
        }),
        1 => Just(Event::MessageNotSent { prompt_id: String::new() }),
        1 => Just(Event::QueueReleased),
        1 => Just(Event::QueueHeld(HoldReason::Cancelled)),
        1 => Just(Event::PromptRemoved { prompt_id: String::new() }),
        2 => prop_oneof![Just(cancel_background_work()), Just(cancel_turn(""))],
        3 => (0i64..4).prop_map(move |number| Event::Update {
            process,
            line: LinePlace { number, ..line() },
            changes: vec![standing_question()],
        }),
        3 => ((0i64..4), any::<bool>()).prop_map(|(number, is_filled)| {
            let row_id = LinePlace { number, ..line() }.row_id(Table::Question);
            let answer = if is_filled { filled() } else { Answer::Declined };
            Event::RequestAnswered { row_id, answer }
        }),
        2 => (0i64..4).prop_map(|number| answered(&LinePlace { number, ..line() }.row_id(Table::Approval))),
    ]
}

/// The event as it comes from the chat's process with this number, with a cancel aimed at the open turn.
fn aimed_at(state: &ChatState, event: Event, number: u32) -> Event {
    let mut event = event;
    match &mut event {
        Event::CancelAsked(CancelTarget::Turn(id)) => {
            *id = state
                .turn
                .as_ref()
                .map(|turn| turn.id.clone())
                .unwrap_or_default();
        }
        Event::PromptRemoved { prompt_id } => {
            *prompt_id = state.queue.last().cloned().unwrap_or_default();
        }
        Event::MessageAnswered {
            process, prompt_id, ..
        } => {
            *process = number;
            *prompt_id = state.going_in.keys().next().cloned().unwrap_or_default();
        }
        Event::MessageNotSent { prompt_id } => {
            let asked = state
                .going_in
                .iter()
                .find(|(_, message)| message.stage == Stage::Asked);
            *prompt_id = asked.map(|(id, _)| id.clone()).unwrap_or_default();
        }
        Event::ScopeBusyChanged { process, .. }
        | Event::AgentReady { process }
        | Event::AgentFailed { process, .. }
        | Event::AgentExited { process, .. }
        | Event::Update { process, .. }
        | Event::RequestReceived { process, .. }
        | Event::TurnEnded { process, .. }
        | Event::LateTurnEnded { process, .. } => *process = number,
        _ => {}
    }
    event
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_state_holds_together_in_any_order_of_events(
        events in proptest::collection::vec(
            (any_event(), proptest::bool::weighted(0.9), -5_000i64..400_000, -100_000i64..200_000),
            0..60,
        ),
        marks_late_end in any::<bool>(),
    ) {
        let limits = Limits { agent_marks_late_turn_end: marks_late_end, ..TAKING };
        let mut submitted = 0;
        let mut reached: Vec<String> = Vec::new();
        let mut removed: Vec<String> = Vec::new();
        let mut state = ChatState::asleep(Vec::new(), HoldReason::AgentStopped);
        let mut now = clocks(0);
        for (event, is_newest_process, passed, jump) in events {
            now.steady.0 += passed;
            now.wall.0 += passed + jump;
            let process = if is_newest_process { state.process } else { state.process.wrapping_sub(1) };
            let mut event = aimed_at(&state, event, process);
            if let Event::PromptSubmitted { prompt_id, .. } = &mut event {
                submitted += 1;
                *prompt_id = format!("prompt-{submitted}");
            }
            let Ok(step) = step(&state, event, now, &limits) else {
                continue;
            };
            reached.extend(sent_turns(&step).into_iter().filter(|id| id.starts_with("prompt-")));
            for change in changes(&step) {
                match change {
                    Change::PromptWentIn { prompt_id } => reached.push(prompt_id),
                    Change::PromptRemoved { prompt_id } if prompt_id.starts_with("prompt-") => removed.push(prompt_id),
                    _ => {}
                }
            }

            let after = &step.state;
            let has_turn_phase = matches!(after.phase, Phase::Running | Phase::Stopping { .. });
            prop_assert_eq!(after.turn.is_some(), has_turn_phase);
            if after.phase != Phase::Running {
                prop_assert!(after.open_requests.is_empty());
            }
            if after.phase == Phase::Asleep {
                prop_assert!(!after.is_working());
                prop_assert!(after.tools_left_running.is_empty());
            }
            let has_typed = after.queue.iter().any(|id| !is_answer_prompt(id));
            prop_assert!(after.queue_held.is_none() || has_typed);
            prop_assert!(after.queue.is_sorted_by_key(|id| !is_answer_prompt(id)));
            // Each prompt is in one place: with the agent, in the queue or taken out by the user.
            let waits = after.queue.iter().filter(|id| id.starts_with("prompt-"));
            let mut everywhere: Vec<&String> = reached.iter().chain(&removed).chain(waits).collect();
            everywhere.sort();
            everywhere.dedup();
            let waiting = after.queue.iter().filter(|id| id.starts_with("prompt-")).count();
            prop_assert_eq!(everywhere.len(), submitted);
            prop_assert_eq!(reached.len() + removed.len() + waiting, submitted);
            prop_assert!(after.going_in.keys().all(|id| after.queue.contains(id)));
            prop_assert!(after.phase != Phase::Asleep || after.going_in.is_empty());
            if after.phase == Phase::Idle && after.going_in.is_empty() {
                prop_assert!(after.queue.is_empty() || after.queue_held.is_some());
                prop_assert!(!after.queue.first().is_some_and(|id| is_answer_prompt(id)));
            }

            let reported = step.effects.iter().any(|effect| matches!(effect, Effect::Report(_)));
            prop_assert_eq!(reported, after.report() != state.report());
            state = step.state;
        }
    }
}
