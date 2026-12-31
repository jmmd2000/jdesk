import type { Agent, ChatRow, ProjectRow } from "$lib/messages/rows";

export const agentNames: Record<Agent, string> = {
  claude: "Claude Code",
  codex: "Codex",
  antigravity: "Antigravity",
};

/** The company that a text for each agent goes to. */
export const vendorNames: Record<Agent, string> = {
  claude: "Anthropic",
  codex: "OpenAI",
  antigravity: "Google",
};

export function chatTitle(chat: Pick<ChatRow, "title" | "title_by_user">): string {
  return chat.title_by_user || chat.title || "New chat";
}

/** The path with the home folder shortened to `~`. */
export function shortenPath(path: string): string {
  return path.replace(/^\/home\/[^/]+/, "~");
}

/** The project's name, or the folder with the home folder shortened to `~`. */
export function chatPlace(chat: Pick<ChatRow, "folder">, project: ProjectRow | undefined): string {
  return project?.name ?? shortenPath(chat.folder);
}
