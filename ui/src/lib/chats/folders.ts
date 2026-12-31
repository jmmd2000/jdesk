import type { ChatRow, ProjectRow } from "$lib/messages/rows";
import { shortenPath } from "./labels";

const recentLimit = 6;

export interface FolderGroup {
  label: string;
  paths: string[];
}

function newestFirst(chats: ChatRow[]): ChatRow[] {
  return chats.filter(chat => chat.archived_at === null && chat.child === null).toSorted((first, second) => second.last_activity_at - first.last_activity_at);
}

/** The chat a new one takes its folder and agent from until others are picked. */
export function newestChat(chats: ChatRow[]): ChatRow | undefined {
  return newestFirst(chats)[0];
}

/** The folders to pick from that hold the text looked for: the projects' own, then those of recent chats. */
export function folderGroups(projects: ProjectRow[], chats: ChatRow[], searchText: string): FolderGroup[] {
  const wanted = searchText.trim().toLowerCase();
  const isWanted = (path: string) => path.toLowerCase().includes(wanted) || shortenPath(path).toLowerCase().includes(wanted);
  const projectPaths = projects.flatMap(project => project.path ?? []).toSorted();
  const recentPaths = new Set(newestFirst(chats).map(chat => chat.folder));
  const otherPaths = [...recentPaths].filter(path => !projectPaths.includes(path));
  return [
    { label: "Projects", paths: projectPaths.filter(isWanted) },
    { label: "Recent", paths: otherPaths.filter(isWanted).slice(0, recentLimit) },
  ].filter(group => group.paths.length > 0);
}

/** Whether the text is a full path, such as `/srv/garden` or `~/garden`, and not a word to look for. */
export function isFullPath(text: string): boolean {
  return text.startsWith("/") || text === "~" || text.startsWith("~/");
}

/** The project in a folder. A typed path can start with `~` or end with a slash. */
export function findProjectAt(projects: ProjectRow[], folder: string): ProjectRow | undefined {
  const plain = (path: string) => shortenPath(path).replace(/(?<=.)\/$/, "");
  return projects.find(project => project.path !== null && plain(project.path) === plain(folder));
}
