import type { PanelID } from "./layout";

/** The panels whose content belongs to the open chat. */
export const chatPanels = ["subagents", "changes", "artefacts", "summary", "mcp"] as const satisfies PanelID[];
export type ChatPanelID = (typeof chatPanels)[number];

/** The panels that are left out because they have nothing to show. `filled` is null on a page without a chat. `asked` were opened by hand in this chat. */
export function emptyPanels(filled: Record<ChatPanelID, boolean> | null, asked: PanelID[]): ChatPanelID[] {
  return chatPanels.filter(panel => filled === null || (!filled[panel] && !asked.includes(panel)));
}
