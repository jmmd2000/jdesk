//! The methods that ask something of a chat.

use std::sync::Arc;

use jdesk_core::api::{
    AgentProblem, AgentsCheckParams, AgentsListParams, AgentsListReply, ApprovalAnswerParams,
    ChatArchiveParams, ChatCancelParams, ChatDeleteParams, ChatHandoverParams, ChatPrepareParams,
    ChatPreviewHandoverParams, ChatPromptParams, ChatReleaseQueueParams, ChatRemovePromptParams,
    ChatRenameParams, ChatSeenParams, ChatSetOptionParams, ChatStartParams, ChatStartReply,
    ChatWakeParams, Done, ErrorCode, FolderFilesParams, FolderFilesReply, FolderInspectParams,
    FolderTrustParams, Method, OutsideArchiveParams, OutsideCloseParams, OutsideForkParams,
    OutsideHolderParams, OutsideHolderReply, OutsideReadParams, OutsideReadReply,
    OutsideRefreshParams, OutsideRefreshReply, ProjectUpdateSummaryParams, QuestionAnswer,
    QuestionAnswerParams, RequestMessage, SetupGetParams, SetupGetReply, SummaryWriteParams,
};
use jdesk_core::change::Answer;
use jdesk_core::chat::Refused;
use jdesk_core::record::Table;
use serde_json::Value;

use super::Api;
use super::client::{ApiError, failed, params, result, unknown_method};
use crate::chats::{ChatError, NewAgent, NewPrompt};
use crate::folder_files::{self, FolderFiles};

pub async fn call(api: &Api, request: &RequestMessage) -> Result<Value, ApiError> {
    let chats = &api.chats;
    let done = match request.method.as_str() {
        AgentsListParams::NAME => {
            let AgentsListParams {} = params(request)?;
            let agents = chats.agents().await.map_err(|error| failed(api, &error))?;
            return result::<AgentsListParams>(api, &AgentsListReply { agents });
        }
        AgentsCheckParams::NAME => {
            let AgentsCheckParams { agent } = params(request)?;
            chats.check_agent(agent).await
        }
        FolderInspectParams::NAME => {
            let params: FolderInspectParams = params(request)?;
            let inspected = chats.inspect_folder(&params.folder, params.agent).await;
            let reply = inspected.map_err(|error| refusal(api, &error))?;
            return result::<FolderInspectParams>(api, &reply);
        }
        FolderFilesParams::NAME => {
            let params: FolderFilesParams = params(request)?;
            let folder = chats
                .folder(&params.folder)
                .map_err(|error| refusal(api, &error))?;
            let FolderFiles { files, more } = folder_files::list(&folder)
                .await
                .map_err(|error| failed(api, &error))?;
            return result::<FolderFilesParams>(api, &FolderFilesReply { files, more });
        }
        FolderTrustParams::NAME => {
            let FolderTrustParams {
                folder,
                agent,
                listed,
            } = params(request)?;
            chats.trust_folder(&folder, agent, &listed).await
        }
        ChatStartParams::NAME => {
            let started = chats.start(params(request)?).await;
            let chat_id = started.map_err(|error| refusal(api, &error))?;
            return result::<ChatStartParams>(api, &ChatStartReply { chat_id });
        }
        ChatPrepareParams::NAME => chats.prepare(params(request)?).await,
        ChatWakeParams::NAME => {
            let ChatWakeParams { chat_id } = params(request)?;
            chats.wake(&chat_id).await
        }
        ChatPromptParams::NAME => {
            let params: ChatPromptParams = params(request)?;
            let prompt = NewPrompt {
                id: params.prompt_id,
                text: params.text,
                attachments: params.attachments.unwrap_or_default(),
            };
            let into_turn = params.into_turn.unwrap_or(false);
            chats.prompt(&params.chat_id, prompt, into_turn).await
        }
        ChatRemovePromptParams::NAME => {
            let params: ChatRemovePromptParams = params(request)?;
            chats.remove_prompt(&params.chat_id, params.prompt_id).await
        }
        ChatReleaseQueueParams::NAME => {
            let params: ChatReleaseQueueParams = params(request)?;
            chats.release_queue(&params.chat_id).await
        }
        ChatCancelParams::NAME => {
            let params: ChatCancelParams = params(request)?;
            chats.cancel(&params.chat_id, params.turn_id).await
        }
        ChatSetOptionParams::NAME => {
            let ChatSetOptionParams {
                chat_id,
                option,
                value,
            } = params(request)?;
            chats.set_option(&chat_id, option, value).await
        }
        ChatPreviewHandoverParams::NAME => {
            let ChatPreviewHandoverParams {
                chat_id,
                agent,
                model,
            } = params(request)?;
            let to = NewAgent { agent, model };
            let preview = chats.preview_handover(&chat_id, &to).await;
            let preview = preview.map_err(|error| refusal(api, &error))?;
            return result::<ChatPreviewHandoverParams>(api, &preview);
        }
        ChatHandoverParams::NAME => {
            let ChatHandoverParams {
                chat_id,
                agent,
                model,
                preview_id,
            } = params(request)?;
            let to = NewAgent { agent, model };
            chats.hand_over(&chat_id, to, preview_id).await
        }
        ChatSeenParams::NAME => {
            let params: ChatSeenParams = params(request)?;
            chats.mark_seen(&params.chat_id, params.change).await
        }
        ChatRenameParams::NAME => {
            let ChatRenameParams { chat_id, title } = params(request)?;
            chats.rename(&chat_id, title).await
        }
        ChatArchiveParams::NAME => {
            let ChatArchiveParams { chat_id, archived } = params(request)?;
            chats.archive(&chat_id, archived).await
        }
        ChatDeleteParams::NAME => {
            let ChatDeleteParams { chat_id } = params(request)?;
            chats.delete(&chat_id).await
        }
        ApprovalAnswerParams::NAME => {
            let params: ApprovalAnswerParams = params(request)?;
            let option_id = params.option_id;
            let answer = Answer::Chosen { option_id };
            chats.answer(Table::Approval, params.id, answer).await
        }
        QuestionAnswerParams::NAME => {
            let params: QuestionAnswerParams = params(request)?;
            let answer = match params.answer {
                QuestionAnswer::Accept { content } => Answer::Filled { values: content },
                QuestionAnswer::Decline => Answer::Declined,
            };
            chats.answer(Table::Question, params.id, answer).await
        }
        ProjectUpdateSummaryParams::NAME => {
            let ProjectUpdateSummaryParams { project_id } = params(request)?;
            chats.update_project_summary(&project_id).await
        }
        SummaryWriteParams::NAME => {
            let SummaryWriteParams { chat_id } = params(request)?;
            chats.write_summary(&chat_id).await
        }
        OutsideRefreshParams::NAME => {
            let OutsideRefreshParams {} = params(request)?;
            let failed = chats.refresh_outside().await;
            return result::<OutsideRefreshParams>(api, &OutsideRefreshReply { failed });
        }
        OutsideReadParams::NAME => {
            let OutsideReadParams { id } = params(request)?;
            let read = chats.read_outside(&id).await;
            let chat_id = read.map_err(|error| refusal(api, &error))?;
            note_told_options(api, chat_id.clone());
            return result::<OutsideReadParams>(api, &OutsideReadReply { chat_id });
        }
        SetupGetParams::NAME => {
            let SetupGetParams {} = params(request)?;
            let agents = chats.setup().await.map_err(|error| failed(api, &error))?;
            return result::<SetupGetParams>(api, &SetupGetReply { agents });
        }
        OutsideForkParams::NAME => {
            let OutsideForkParams { chat_id } = params(request)?;
            chats.fork_outside(&chat_id).await
        }
        OutsideHolderParams::NAME => {
            let OutsideHolderParams { chat_id } = params(request)?;
            let found = chats.closable_holder(&chat_id).await;
            let closable = found.map_err(|error| refusal(api, &error))?;
            return result::<OutsideHolderParams>(api, &OutsideHolderReply { closable });
        }
        OutsideCloseParams::NAME => {
            let OutsideCloseParams { chat_id, holder } = params(request)?;
            chats.close_holder(&chat_id, &holder).await
        }
        OutsideArchiveParams::NAME => {
            let OutsideArchiveParams { id } = params(request)?;
            chats.archive_outside(&id).await
        }
        other => return Err(unknown_method(other)),
    };
    done.map_err(|error| refusal(api, &error))?;
    // Every method that comes to here replies with `Done`.
    result::<ChatPromptParams>(api, &Done {})
}

/// Shows what the session last ran on, a moment after the chat is there. The agent takes too long for the user to wait.
fn note_told_options(api: &Api, chat_id: String) {
    let (chats, log) = (Arc::clone(&api.chats), api.log.clone());
    tokio::spawn(async move {
        if let Err(error) = chats.note_told_options(&chat_id).await {
            log.trouble(
                &format!("chat {chat_id} has no model from its session"),
                &error,
            );
        }
    });
}

fn refusal(api: &Api, error: &ChatError) -> ApiError {
    let code = match error {
        ChatError::UnknownChat => ErrorCode::UnknownChat,
        ChatError::UnknownRequest => ErrorCode::UnknownRequest,
        ChatError::AgentUnavailable(_, AgentProblem::NotInstalled { .. }) => {
            ErrorCode::AgentUnavailable
        }
        ChatError::AgentUnavailable(..) => ErrorCode::AgentNotReady,
        ChatError::FolderMissing(_) => ErrorCode::FolderMissing,
        ChatError::FolderNotTrusted => ErrorCode::FolderNotTrusted,
        ChatError::FolderChanged => ErrorCode::FolderChanged,
        ChatError::LiveLimit { .. } => ErrorCode::LiveLimit,
        ChatError::LowMemory => ErrorCode::LowMemory,
        ChatError::ContentMissing(_) => ErrorCode::ContentMissing,
        ChatError::OptionRefused { .. } => ErrorCode::OptionRefused,
        ChatError::AgentFailed(_) | ChatError::NoSummary | ChatError::ChatNotSummedUp { .. } => {
            ErrorCode::AgentFailed
        }
        ChatError::Own
        | ChatError::UnknownSummary
        | ChatError::EmptyPrompt
        | ChatError::BadPromptID
        | ChatError::PromptIDTaken
        | ChatError::TooManyAttachments(_)
        | ChatError::BadAttachment { .. }
        | ChatError::NotOffered { .. }
        | ChatError::UnknownOption(_) => ErrorCode::BadParams,
        ChatError::Refused(Refused::NothingToCancel) => ErrorCode::NotRunning,
        ChatError::Refused(Refused::RequestNotOpen) => ErrorCode::AlreadyAnswered,
        ChatError::Refused(Refused::PromptNotQueued) => ErrorCode::NotQueued,
        ChatError::Refused(Refused::AnswerDoesNotFit) => ErrorCode::BadParams,
        // The helper itself asks for these, never a client.
        ChatError::NotPrepared | ChatError::Refused(Refused::AlreadyAwake | Refused::NotIdle) => {
            ErrorCode::Internal
        }
        ChatError::Working => ErrorCode::TurnRunning,
        ChatError::SummariesOff => ErrorCode::SummariesOff,
        ChatError::NothingSaid => ErrorCode::NothingSaid,
        ChatError::PreviewChanged => ErrorCode::PreviewChanged,
        ChatError::Archived => ErrorCode::ReadOnly,
        ChatError::OpenElsewhere => ErrorCode::OpenElsewhere,
        ChatError::NotClosed => ErrorCode::NotClosed,
        ChatError::SessionGone => ErrorCode::SessionGone,
        ChatError::Agent(error) => {
            api.log
                .trouble("an agent did not do what it was asked", &error);
            ErrorCode::AgentUnavailable
        }
        // The client loses its connection next.
        ChatError::Stopping => ErrorCode::Internal,
        ChatError::Helper(error) => return failed(api, error),
    };
    ApiError::new(code, error.to_string())
}
