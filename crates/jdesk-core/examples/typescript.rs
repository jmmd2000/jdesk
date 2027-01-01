//! Prints the TypeScript types of the API. `pnpm types` writes them into the interface.

use jdesk_core::api::*;
use jdesk_core::artefact::*;
use jdesk_core::attachment::*;
use jdesk_core::mcp_server::*;
use jdesk_core::mcp_use::*;
use jdesk_core::options::*;
use jdesk_core::page_log::*;
use jdesk_core::project_summary::*;
use jdesk_core::quota::*;
use jdesk_core::record::*;
use jdesk_core::settings::*;
use jdesk_core::shared_server::*;
use jdesk_core::trust::*;
use ts_rs::{Config, TS};

fn main() {
    // Every number the API sends fits a JavaScript number, so no `bigint`.
    let config = Config::default().with_large_int("number");

    println!("// Generated from the Rust types by `pnpm types`. Do not edit.");
    println!("/* eslint-disable max-lines -- it has every type of the API */\n");
    println!("export const API_VERSION = {API_VERSION};\n");

    println!("/** Each method's parameters and the `result` of its reply. */");
    println!("export interface Methods {{");
    print_method::<HelloParams>(&config);
    print_method::<ChatsListParams>(&config);
    print_method::<ChatHistoryParams>(&config);
    print_method::<ChatChangesParams>(&config);
    print_method::<ChatSubagentsParams>(&config);
    print_method::<ChatArtefactsParams>(&config);
    print_method::<ArtefactsListParams>(&config);
    print_method::<ArtefactOpenParams>(&config);
    print_method::<ArtefactSetScriptsParams>(&config);
    print_method::<ArtefactSaveAnswersParams>(&config);
    print_method::<ChangesSinceParams>(&config);
    print_method::<UsageGetParams>(&config);
    print_method::<SearchFindParams>(&config);
    print_method::<LayoutGetParams>(&config);
    print_method::<LayoutSetParams>(&config);
    print_method::<AgentsListParams>(&config);
    print_method::<FolderInspectParams>(&config);
    print_method::<FolderTrustParams>(&config);
    print_method::<FolderFilesParams>(&config);
    print_method::<ChatPrepareParams>(&config);
    print_method::<ChatStartParams>(&config);
    print_method::<ChatWakeParams>(&config);
    print_method::<ChatPromptParams>(&config);
    print_method::<ChatRemovePromptParams>(&config);
    print_method::<ChatReleaseQueueParams>(&config);
    print_method::<ChatCancelParams>(&config);
    print_method::<ChatSetOptionParams>(&config);
    print_method::<ChatPreviewHandoverParams>(&config);
    print_method::<ChatHandoverParams>(&config);
    print_method::<ChatSeenParams>(&config);
    print_method::<ChatRenameParams>(&config);
    print_method::<ChatArchiveParams>(&config);
    print_method::<ChatDeleteParams>(&config);
    print_method::<ApprovalAnswerParams>(&config);
    print_method::<QuestionAnswerParams>(&config);
    print_method::<SummaryWriteParams>(&config);
    print_method::<SummaryWorkParams>(&config);
    print_method::<ProjectSummaryParams>(&config);
    print_method::<ProjectUpdateCostParams>(&config);
    print_method::<ProjectUpdateSummaryParams>(&config);
    print_method::<OutsideRefreshParams>(&config);
    print_method::<OutsideReadParams>(&config);
    print_method::<OutsideFollowParams>(&config);
    print_method::<OutsideForkParams>(&config);
    print_method::<OutsideHolderParams>(&config);
    print_method::<OutsideCloseParams>(&config);
    print_method::<OutsideArchiveParams>(&config);
    print_method::<ChatServersParams>(&config);
    print_method::<ServersListParams>(&config);
    print_method::<ServersSaveParams>(&config);
    print_method::<ServersRemoveParams>(&config);
    print_method::<ServersFoundParams>(&config);
    print_method::<ServersShareParams>(&config);
    print_method::<ServersImagesParams>(&config);
    print_method::<ServersSetImageParams>(&config);
    print_method::<SettingsGetParams>(&config);
    print_method::<SettingsSetParams>(&config);
    print_method::<BackupSetFolderParams>(&config);
    print_method::<BackupRunParams>(&config);
    print_method::<BackupAccessParams>(&config);
    print_method::<BackgroundGetParams>(&config);
    print_method::<BackgroundSetParams>(&config);
    print_method::<ScreenSetParams>(&config);
    print_method::<PageLogParams>(&config);
    print_method::<ReportGetParams>(&config);
    print_method::<AgentsCheckParams>(&config);
    print_method::<SetupGetParams>(&config);
    println!("}}\n");

    print_type::<HelloParams>(&config);
    print_type::<HelloReply>(&config);
    print_type::<ChatsListParams>(&config);
    print_type::<ChatsListReply>(&config);
    print_type::<ChatHistoryParams>(&config);
    print_type::<ChatHistoryReply>(&config);
    print_type::<ChatChangesParams>(&config);
    print_type::<ChatRowsReply>(&config);
    print_type::<ChatSubagentsParams>(&config);
    print_type::<ChatArtefactsParams>(&config);
    print_type::<ArtefactsListParams>(&config);
    print_type::<ArtefactsListReply>(&config);
    print_type::<ArtefactOpenParams>(&config);
    print_type::<ArtefactOpenReply>(&config);
    print_type::<ArtefactSetScriptsParams>(&config);
    print_type::<ArtefactSaveAnswersParams>(&config);
    print_type::<ChangesSinceParams>(&config);
    print_type::<ChangesSinceReply>(&config);
    print_type::<SearchFindParams>(&config);
    print_type::<SearchFindReply>(&config);
    print_type::<SearchResult>(&config);
    print_type::<SearchHit>(&config);
    print_type::<SnippetPiece>(&config);
    print_type::<UsageGetParams>(&config);
    print_type::<UsageGetReply>(&config);
    print_type::<QuotaMeter>(&config);
    print_type::<ChatUsage>(&config);
    print_type::<AgentTokens>(&config);
    print_type::<LayoutGetParams>(&config);
    print_type::<LayoutGetReply>(&config);
    print_type::<LayoutSetParams>(&config);
    print_type::<Done>(&config);
    print_type::<AgentsListParams>(&config);
    print_type::<AgentsListReply>(&config);
    print_type::<AgentProblem>(&config);
    print_type::<AgentChoice>(&config);
    print_type::<FolderInspectParams>(&config);
    print_type::<FolderInspectReply>(&config);
    print_type::<FolderRun>(&config);
    print_type::<RunKind>(&config);
    print_type::<FolderTrustParams>(&config);
    print_type::<FolderFilesParams>(&config);
    print_type::<FolderFilesReply>(&config);
    print_type::<ChatPrepareParams>(&config);
    print_type::<ChatStartParams>(&config);
    print_type::<ChatWakeParams>(&config);
    print_type::<ChatStartReply>(&config);
    print_type::<ChatPromptParams>(&config);
    print_type::<ContentReply>(&config);
    print_type::<ChatRemovePromptParams>(&config);
    print_type::<ChatReleaseQueueParams>(&config);
    print_type::<ChatCancelParams>(&config);
    print_type::<ChatSetOptionParams>(&config);
    print_type::<ChatPreviewHandoverParams>(&config);
    print_type::<HandoverPreview>(&config);
    print_type::<ChatHandoverParams>(&config);
    print_type::<ChatSeenParams>(&config);
    print_type::<ChatRenameParams>(&config);
    print_type::<ChatArchiveParams>(&config);
    print_type::<ChatDeleteParams>(&config);
    print_type::<ApprovalAnswerParams>(&config);
    print_type::<QuestionAnswerParams>(&config);
    print_type::<QuestionAnswer>(&config);
    print_type::<SummaryWriteParams>(&config);
    print_type::<SummaryWorkParams>(&config);
    print_type::<ProjectSummaryParams>(&config);
    print_type::<ProjectSummaryReply>(&config);
    print_type::<ProjectSummary>(&config);
    print_type::<SummedUpChat>(&config);
    print_type::<ProjectUpdateCostParams>(&config);
    print_type::<ProjectUpdateCostReply>(&config);
    print_type::<ProjectUpdateSummaryParams>(&config);
    print_type::<SummaryWorkReply>(&config);
    print_type::<ChatToSumUp>(&config);
    print_type::<FailedSummary>(&config);
    print_type::<OutsideRefreshParams>(&config);
    print_type::<OutsideRefreshReply>(&config);
    print_type::<OutsideReadParams>(&config);
    print_type::<OutsideReadReply>(&config);
    print_type::<OutsideFollowParams>(&config);
    print_type::<OutsideForkParams>(&config);
    print_type::<OutsideHolderParams>(&config);
    print_type::<OutsideHolderReply>(&config);
    print_type::<OutsideCloseParams>(&config);
    print_type::<OutsideArchiveParams>(&config);
    print_type::<ChatServersParams>(&config);
    print_type::<ChatServersReply>(&config);
    print_type::<ChatServer>(&config);
    print_type::<ServerOrigin>(&config);
    print_type::<ServerState>(&config);
    print_type::<CalledTool>(&config);
    print_type::<CallingTurn>(&config);
    print_type::<ServersListParams>(&config);
    print_type::<ServersListReply>(&config);
    print_type::<ServersSaveParams>(&config);
    print_type::<ServersRemoveParams>(&config);
    print_type::<ServersFoundParams>(&config);
    print_type::<ServersFoundReply>(&config);
    print_type::<FoundServer>(&config);
    print_type::<Sharing>(&config);
    print_type::<ServersShareParams>(&config);
    print_type::<ServersImagesParams>(&config);
    print_type::<ServersImagesReply>(&config);
    print_type::<ServerImage>(&config);
    print_type::<ServersSetImageParams>(&config);
    print_type::<McpServer>(&config);
    print_type::<ServerConnection>(&config);
    print_type::<ServerValue>(&config);
    print_type::<SettingsGetParams>(&config);
    print_type::<SettingsGetReply>(&config);
    print_type::<Limit>(&config);
    print_type::<OlderChats>(&config);
    print_type::<BackupState>(&config);
    print_type::<SettingsSetParams>(&config);
    print_type::<Settings>(&config);
    print_type::<AlertSettings>(&config);
    print_type::<NewChatSettings>(&config);
    print_type::<SummarySettings>(&config);
    print_type::<BackupSettings>(&config);
    print_type::<BackupSetFolderParams>(&config);
    print_type::<BackupSetFolderReply>(&config);
    print_type::<BackupRunParams>(&config);
    print_type::<BackupAccessParams>(&config);
    print_type::<BackupAccessReply>(&config);
    print_type::<BackgroundGetParams>(&config);
    print_type::<BackgroundReply>(&config);
    print_type::<BackgroundSetParams>(&config);
    print_type::<ChosenModel>(&config);
    print_type::<SharedMode>(&config);
    print_type::<ScreenSetParams>(&config);
    print_type::<PageLogParams>(&config);
    print_type::<PageSource>(&config);
    print_type::<Browser>(&config);
    print_type::<BrowserName>(&config);
    print_type::<PageLine>(&config);
    print_type::<PageKind>(&config);
    print_type::<PageEvent>(&config);
    print_type::<ErrorSource>(&config);
    print_type::<ErrorName>(&config);
    print_type::<BrowserWords>(&config);
    print_type::<LoadedKind>(&config);
    print_type::<CodePlace>(&config);
    print_type::<ReportGetParams>(&config);
    print_type::<ReportGetReply>(&config);
    print_type::<AgentsCheckParams>(&config);
    print_type::<SetupGetParams>(&config);
    print_type::<SetupGetReply>(&config);
    print_type::<AgentSetup>(&config);
    print_type::<Instructions>(&config);
    print_type::<InstructionsState>(&config);
    print_type::<SetupServer>(&config);
    print_type::<ServerSource>(&config);

    print_type::<Protocol>(&config);
    print_type::<RequestID>(&config);
    print_type::<RequestMessage>(&config);
    print_type::<ReplyMessage>(&config);
    print_type::<ErrorMessage>(&config);
    print_type::<ErrorBody>(&config);
    print_type::<ErrorData>(&config);
    print_type::<ErrorCode>(&config);
    print_type::<HelperMessage>(&config);
    print_type::<HelperEvent>(&config);
    print_type::<Changed>(&config);
    print_type::<Stream>(&config);
    print_type::<Gone>(&config);

    print_type::<Row>(&config);
    print_type::<Chat>(&config);
    print_type::<ChildOrigin>(&config);
    print_type::<Project>(&config);
    print_type::<WaitingPrompt>(&config);
    print_type::<ChatStatus>(&config);
    print_type::<HoldReason>(&config);
    print_type::<Origin>(&config);
    print_type::<Segment>(&config);
    print_type::<OptionKind>(&config);
    print_type::<SessionOptions>(&config);
    print_type::<OptionChoice>(&config);
    print_type::<CommandSource>(&config);
    print_type::<SlashCommand>(&config);
    print_type::<CommandInput>(&config);
    print_type::<Agent>(&config);
    print_type::<SegmentSource>(&config);
    print_type::<Turn>(&config);
    print_type::<TurnKind>(&config);
    print_type::<TurnStatus>(&config);
    print_type::<CancelStep>(&config);
    print_type::<Message>(&config);
    print_type::<Attachment>(&config);
    print_type::<Role>(&config);
    print_type::<ToolCall>(&config);
    print_type::<FileDiff>(&config);
    print_type::<Subagent>(&config);
    print_type::<Approval>(&config);
    print_type::<Question>(&config);
    print_type::<Summary>(&config);
    print_type::<OutsideSession>(&config);
    print_type::<Usage>(&config);
    print_type::<Artefact>(&config);
    print_type::<Answer>(&config);
    print_type::<ArtefactKind>(&config);
    print_type::<ArtefactVersion>(&config);
    print_type::<Layout>(&config);
    print_type::<PanelLayout>(&config);
    print_type::<Docks>(&config);
    print_type::<Dock>(&config);
    print_type::<serde_json::Value>(&config);
}

fn print_method<Params>(config: &Config)
where
    Params: Method + TS,
    Params::Reply: TS,
{
    let params = Params::name(config);
    let reply = Params::Reply::name(config);
    println!(
        "  \"{}\": {{ params: {params}; result: {reply} }};",
        Params::NAME
    );
}

/// A type that is used and not printed here fails the interface's type check, because nothing defines it.
fn print_type<Type: TS>(config: &Config) {
    let docs = Type::docs().unwrap_or_default();
    let text = format!("{docs}export {}\n", Type::decl(config));
    println!("{}\n", with_short_comments(&text));
}

/// Puts each comment that holds one line of text on one line. `ts-rs` gives every comment three or more.
fn with_short_comments(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let count = lines.len();
        let ends_short_comment =
            line.trim() == "*/" && count >= 2 && lines[count - 2].trim_end().ends_with("/**");
        if !ends_short_comment {
            lines.push(line.to_string());
            continue;
        }
        let text = lines.pop().unwrap_or_default();
        let start = lines.pop().unwrap_or_default();
        let text = text.trim_start().trim_start_matches('*').trim();
        lines.push(format!("{} {text} */", start.trim_end()));
    }
    lines.join("\n")
}
