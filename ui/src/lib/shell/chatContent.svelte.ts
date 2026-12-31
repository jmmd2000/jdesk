import { canWriteNote, findNoteTurn } from "$lib/chats/notes";
import type { ChatPart } from "$lib/data/rowStore";
import { helper } from "$lib/helper.svelte";
import type { ChatRow } from "$lib/messages/rows";
import type { PanelID } from "./layout";
import { openChat } from "./openChat.svelte";
import { chatPanels, type ChatPanelID } from "./panelContent";

/** Asks for what the panels of the open chat show. Whether a panel has something is only known after that. */
export function loadChatContent(): void {
  const chatID = openChat.row?.id;
  if (chatID === undefined) return;
  if (helper.offers("subagents")) helper.openSubagents(chatID);
  helper.openChanges(chatID);
  helper.openArtefacts(chatID);
}

/** Which panels have something to show in a chat. One that didn't load has its Retry button. */
export function filledPanels({ id }: ChatRow): Record<ChatPanelID, boolean> {
  const rows = helper.rows;
  const hasFailed = (part: ChatPart) => rows.findPartStatus(part, id) === "failed";
  return {
    subagents: hasFailed("subagents") || rows.chatSubagents(id).length > 0 || rows.childChats(id).length > 0,
    changes: hasFailed("changes") || rows.changingCalls(id).length > 0,
    artefacts: hasFailed("artefacts") || rows.chatArtefacts(id).length > 0,
    note: rows.newestNote(note => note.chat_id === id) !== undefined || findNoteTurn(rows.chatRows(id)) !== undefined,
  };
}

/** The panels of the open chat to choose from: those with something to show, and the note while one can be written. */
export function offeredChatPanels(): PanelID[] {
  const chat = openChat.row;
  if (!chat) return [];
  const filled = filledPanels(chat);
  return chatPanels.filter(panel => filled[panel] || (panel === "note" && canWriteNote(chat)));
}
