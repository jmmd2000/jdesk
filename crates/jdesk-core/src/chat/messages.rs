//! The rules for a message that goes into a turn that runs.
//!
//! A message stays in the queue until the agent has surely taken it. The agent's answer only says that it has the message.
//! It takes it at its next step, and a turn that is cancelled before that leaves it out.

use std::time::Duration;

use super::rules::Chat;
use super::{Effect, GoingIn, Phase, Stage};
use crate::change::{Change, Write};
use crate::record::{HoldReason, Role, TurnKind};

/// How long the agent may take to answer about a message once its turn has ended.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

impl Chat<'_> {
    pub(super) fn prompt_submitted(&mut self, prompt_id: String, into_turn: bool) {
        self.state.queue.push(prompt_id.clone());
        let turn_id = match &self.state.turn {
            Some(turn) if into_turn && turn.kind != TurnKind::Summary => turn.id.clone(),
            _ => return self.send_next_prompt(),
        };
        if self.state.phase != Phase::Running || !self.limits.takes_messages {
            return;
        }
        let is_asking = !self.state.open_requests.is_empty();
        let message = GoingIn {
            turn_id,
            stage: Stage::Asked,
            waits_for_mark: is_asking && self.limits.keeps_messages_for_requests,
        };
        self.state.going_in.insert(prompt_id.clone(), message);
        let goes_in = Change::PromptGoesIn {
            prompt_id: prompt_id.clone(),
            goes_in: true,
        };
        self.write(None, vec![goes_in]);
        self.effects.push(Effect::SendIntoTurn { prompt_id });
    }

    /// A message that was not accepted waits in the queue like any other.
    pub(super) fn message_answered(&mut self, prompt_id: &str, is_accepted: bool) {
        let Some(message) = self.state.going_in.get_mut(prompt_id) else {
            return;
        };
        if is_accepted && message.stage == Stage::Asked {
            let turn = self.state.turn.as_ref();
            message.stage = Stage::Accepted {
                agent_message_id: turn.and_then(|turn| turn.agent_message_id.clone()),
                has_step_ended: false,
            };
            return;
        }
        if matches!(message.stage, Stage::Accepted { .. }) {
            return;
        }
        let was_taken = matches!(
            message.stage,
            Stage::Overtaken {
                ended_well: true,
                ..
            }
        );
        if is_accepted && was_taken {
            let turn_id = message.turn_id.clone();
            let went_in = self.went_in(prompt_id);
            self.effects.push(Effect::Write(Write {
                turn_id: Some(turn_id),
                line: None,
                at: self.now.wall.0,
                changes: vec![went_in],
            }));
        } else {
            let waits = self.waits(prompt_id);
            self.write(None, vec![waits]);
        }
        self.send_next_prompt();
    }

    /// Puts the messages in the thread that the agent took before it started what the change tells of.
    pub(super) fn follow_step(&mut self, change: &Change) {
        let Some(turn) = &mut self.state.turn else {
            return;
        };
        let is_main = |session_id: &String| !self.state.subagents.contains(session_id);
        let (new_id, starts_call, has_ended) = match change {
            Change::Message(piece) if piece.role != Role::User && is_main(&piece.session_id) => {
                (piece.agent_message_id.clone(), false, false)
            }
            Change::ToolCall(call) if is_main(&call.session_id) => {
                (None, call.starts_call, call.is_running() == Some(false))
            }
            _ => return,
        };
        let is_message = matches!(change, Change::Message(_));
        if new_id.is_some() {
            turn.agent_message_id.clone_from(&new_id);
        }

        let mut taken = Vec::new();
        for (prompt_id, message) in &mut self.state.going_in {
            let Stage::Accepted {
                agent_message_id,
                has_step_ended,
            } = &mut message.stage
            else {
                continue;
            };
            let is_next_message =
                new_id.is_some() && agent_message_id.is_some() && *agent_message_id != new_id;
            let is_after_end = *has_step_ended && (is_message || starts_call);
            if is_after_end || (is_next_message && !message.waits_for_mark) {
                taken.push(prompt_id.clone());
                continue;
            }
            if agent_message_id.is_none() {
                agent_message_id.clone_from(&new_id);
            }
            *has_step_ended |= has_ended && !message.waits_for_mark;
        }
        let changes = self.went_in_order(&taken);
        self.write(None, changes);
    }

    /// The agent has finished a piece of work, and takes what it has kept before it starts another.
    pub(super) fn note_mark(&mut self) {
        for message in self.state.going_in.values_mut() {
            if let Stage::Accepted { has_step_ended, .. } = &mut message.stage {
                *has_step_ended = true;
            }
        }
    }

    /// Decides about the messages of a turn that ends. An agent that ends its turn well has taken what it accepted. After
    /// any other end nothing tells, so the message stays in the queue.
    pub(super) fn settle_messages(&mut self, ended_well: bool) -> Vec<Change> {
        let since = self.now.steady;
        let mut accepted = Vec::new();
        for (prompt_id, message) in &mut self.state.going_in {
            match message.stage {
                Stage::Accepted { .. } => accepted.push(prompt_id.clone()),
                Stage::Asked => message.stage = Stage::Overtaken { since, ended_well },
                Stage::Overtaken { .. } => {}
            }
        }
        if ended_well {
            return self.went_in_order(&accepted);
        }
        accepted.iter().map(|id| self.waits(id)).collect()
    }

    /// Leaves every message in the queue, because the agent is gone.
    pub(super) fn keep_messages(&mut self) -> Vec<Change> {
        let prompt_ids: Vec<String> = self.state.going_in.keys().cloned().collect();
        prompt_ids.iter().map(|id| self.waits(id)).collect()
    }

    /// Holds the queue when the agent never says whether it took a message. To send it again could be a second time. An answer
    /// to a question that waited for that is sent now, because it is never held.
    pub(super) fn give_up_on_answers(&mut self) {
        let is_late = self.state.going_in.values().any(|message| {
            matches!(message.stage, Stage::Overtaken { since, .. } if self.has_passed(ANSWER_LIMIT, since))
        });
        if is_late {
            let changes = self.keep_messages();
            self.write(None, changes);
            self.hold_queue(HoldReason::TurnFailed);
            self.send_next_prompt();
        }
    }

    /// In the order in which they were sent.
    fn went_in_order(&mut self, prompt_ids: &[String]) -> Vec<Change> {
        let queue = self.state.queue.clone();
        let in_order = queue.iter().filter(|id| prompt_ids.contains(id));
        in_order.map(|id| self.went_in(id)).collect()
    }

    fn went_in(&mut self, prompt_id: &str) -> Change {
        self.state.going_in.remove(prompt_id);
        self.state.queue.retain(|queued| queued != prompt_id);
        if !self.has_typed_prompts() {
            self.state.queue_held = None;
        }
        Change::PromptWentIn {
            prompt_id: prompt_id.to_string(),
        }
    }

    fn waits(&mut self, prompt_id: &str) -> Change {
        self.state.going_in.remove(prompt_id);
        Change::PromptGoesIn {
            prompt_id: prompt_id.to_string(),
            goes_in: false,
        }
    }
}
