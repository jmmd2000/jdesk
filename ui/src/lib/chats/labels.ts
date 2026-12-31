import type { Agent, ChatRow, ProjectRow } from "$lib/messages/rows";

export const agentNames: Record<Agent, string> = {
  claude: "Claude Code",
  codex: "Codex",
  antigravity: "Antigravity",
};

export function chatTitle(chat: ChatRow): string {
  return chat.title_by_user || chat.title || "New chat";
}

/** The project's name, or the folder with the home folder shortened to `~`. */
export function chatPlace(chat: ChatRow, project: ProjectRow | undefined): string {
  return project?.name ?? chat.folder.replace(/^\/home\/[^/]+/, "~");
}
