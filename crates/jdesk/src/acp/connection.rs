//! What a chat can send to its agent once the session is open.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::{Agent, Error, UntypedMessage};
use jdesk_core::agent::{Agent as AgentRules, ModeSetting};
use jdesk_core::change::{Answer, RequestKind};
use jdesk_core::line::name_prompt;
use jdesk_core::options::{OptionKind, option_id};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::answers::Answers;

/// How long an agent gets to close its session before its input is closed anyway.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);

/// An open session. Dropping it closes the agent's input.
pub struct Connection {
    pub(super) client: ConnectionTo<Agent>,
    pub(super) session_id: String,
    pub(super) answers: Arc<Answers>,
    /// The agent's own ID of the session's model and effort options.
    pub(super) option_ids: HashMap<OptionKind, String>,
    /// Whether the agent takes a message into a turn that runs.
    pub(super) takes_messages: bool,
    /// The agent's own process.
    pub(super) process_id: Option<u32>,
    /// The connection stays open until this is dropped.
    pub(super) _keep_open: oneshot::Sender<()>,
}

impl Connection {
    pub fn process_id(&self) -> Option<u32> {
        self.process_id
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Sends a prompt. The reply comes at the end of the turn, as an event.
    pub fn send_prompt(&self, content: Vec<Value>) -> Result<(), Error> {
        let params = json!({
            "sessionId": self.session_id,
            "prompt": content,
        });
        let request = UntypedMessage::new("session/prompt", params)?;
        self.client.send_request(request).detach();
        Ok(())
    }

    pub fn takes_messages(&self) -> bool {
        self.takes_messages
    }

    /// Hands a prompt to the turn that runs. The answer comes as an event.
    pub fn send_into_turn(
        &self,
        agent: &dyn AgentRules,
        prompt_id: &str,
        content: Vec<Value>,
    ) -> Result<(), Error> {
        let (method, mut params) = agent
            .turn_message(&self.session_id, content)
            .ok_or_else(Error::method_not_found)?;
        name_prompt(&mut params, prompt_id);
        let request = UntypedMessage::new(method, params)?;
        self.client.send_request(request).detach();
        Ok(())
    }

    /// Sends a new mode at once, so what is sent after it comes under it. The future gives the agent's last reply.
    pub fn send_mode(
        &self,
        setting: ModeSetting<'_>,
    ) -> Result<impl Future<Output = Result<Value, Error>> + use<>, Error> {
        let mut answers = Vec::new();
        for (method, params) in mode_requests(&self.session_id, setting) {
            let request = UntypedMessage::new(method, params)?;
            answers.push(self.client.send_request(request).block_task());
        }
        Ok(async move {
            let mut reply = Value::Null;
            for answer in answers {
                reply = answer.await?;
            }
            Ok(reply)
        })
    }

    /// Sends a new model or effort level at once, so what is sent after it comes under it.
    /// The future gives the agent's reply. It is `None` for an option that the session does not have.
    pub fn send_option(
        &self,
        option: OptionKind,
        value: &str,
    ) -> Result<Option<impl Future<Output = Result<Value, Error>> + use<>>, Error> {
        let Some(id) = self.option_ids.get(&option) else {
            return Ok(None);
        };
        let params = json!({ "sessionId": self.session_id, "configId": id, "value": value });
        let request = UntypedMessage::new("session/set_config_option", params)?;
        Ok(Some(self.client.send_request(request).block_task()))
    }

    /// Takes the IDs of the options from a reply that lists them. Another model may have other options.
    pub fn note_options(&mut self, reply: &Value) {
        if reply["configOptions"].is_array() {
            self.option_ids = option_ids(&reply["configOptions"]);
        }
    }

    pub fn send_cancel(&self) -> Result<(), Error> {
        let params = json!({ "sessionId": self.session_id });
        self.client
            .send_notification(UntypedMessage::new("session/cancel", params)?)
    }

    pub fn send_answer(&self, kind: RequestKind, request_id: &Value, answer: &Answer) {
        self.answers.give(request_id, answer.to_reply(kind));
    }

    /// Lets the agent save its session. One that does not answer in time loses nothing that was asked of it.
    pub async fn close_session(&self) {
        let params = json!({ "sessionId": self.session_id });
        let _ = tokio::time::timeout(CLOSE_LIMIT, ask(&self.client, "session/close", params)).await;
    }
}

pub(super) fn option_ids(config: &Value) -> HashMap<OptionKind, String> {
    [OptionKind::Model, OptionKind::Effort]
        .into_iter()
        .filter_map(|option| Some((option, option_id(config, option)?)))
        .collect()
}

/// The requests that put a session in a mode, each with its method. The mode itself goes first.
pub(super) fn mode_requests(
    session_id: &str,
    setting: ModeSetting<'_>,
) -> Vec<(&'static str, Value)> {
    let mode = json!({ "sessionId": session_id, "modeId": setting.mode });
    let mut requests = vec![("session/set_mode", mode)];
    if let Some((id, value)) = setting.option {
        let option = json!({ "sessionId": session_id, "configId": id, "value": value });
        requests.push(("session/set_config_option", option));
    }
    requests
}

/// Sends a request and waits for the reply.
pub(super) async fn ask(
    client: &ConnectionTo<Agent>,
    method: &str,
    params: Value,
) -> Result<Value, Error> {
    let request = UntypedMessage::new(method, params)?;
    client.send_request(request).block_task().await
}
