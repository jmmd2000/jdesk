import { canWriteSummary } from "$lib/chats/summaries";
import type { ChatPart } from "$lib/data/rowStore";
import { helper } from "$lib/helper.svelte";
import { chatServers } from "$lib/mcp/chatServers.svelte";
import type { ChatRow } from "$lib/messages/rows";
import { summaryWork } from "$lib/summaries/summaryWork.svelte";
import type { PanelID } from "./layout";
import { openChat } from "./openChat.svelte";
import { chatPanels, type ChatPanelID } from "./panelContent";

/** Asks for what the panels of the open chat show. Whether a panel has something is only known after that. */
export function loadChatContent(): void {
  const chat = openChat.row;
  if (!chat) return;
  const chatID = chat.id;
  if (helper.offers("subagents")) helper.openSubagents(chatID);
  helper.openChanges(chatID);
  helper.openArtefacts(chatID);
  // They can be others once a turn has started or ended, and when a call has.
  const { segments, turns, toolCalls } = helper.rows.chatRows(chatID);
  const ownTurns = [...turns.values()].filter(turn => segments.some(segment => segment.id === turn.segment_id));
  const endedCalls = toolCalls.filter(call => call.ended_at !== null);
  const moment = [helper.readyConnection, chat.state, ownTurns.length, toolCalls.length, endedCalls.length].join(" ");
  if (helper.readyConnection > 0 && helper.offers("chatServers")) void chatServers.keepUp(chatID, moment);
}

/** Which panels have something to show in a chat. One that didn't load has its Retry button. */
export function filledPanels({ id }: ChatRow): Record<ChatPanelID, boolean> {
  const rows = helper.rows;
  const hasFailed = (part: ChatPart) => rows.findPartStatus(part, id) === "failed";
  return {
    subagents: hasFailed("subagents") || rows.chatSubagents(id).length > 0 || rows.childChats(id).length > 0,
    changes: hasFailed("changes") || rows.changingCalls(id).length > 0,
    artefacts: hasFailed("artefacts") || rows.chatArtefacts(id).length > 0,
    summary: rows.newestSummary(summary => summary.chat_id === id) !== undefined || summaryWork.askedAt(id) !== undefined || summaryWork.problemOf(id) !== undefined,
    mcp: chatServers.problemOf(id) !== undefined || (chatServers.of(id)?.servers.length ?? 0) > 0,
  };
}

/** The panels of the open chat to choose from: those with something to show, and the summary while one can be written. */
export function offeredChatPanels(): PanelID[] {
  const chat = openChat.row;
  if (!chat) return [];
  const filled = filledPanels(chat);
  return chatPanels.filter(panel => filled[panel] || (panel === "summary" && canWriteSummary(chat)));
}
