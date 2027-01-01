import type { Agent, ChatRow, ProjectRow } from "$lib/messages/rows";
import { agentNames } from "./labels";
import type { ListEntry } from "./listEntries";

export const groupings = ["project", "agent", "state", "recent"] as const;
export type Grouping = (typeof groupings)[number];

export interface ChatGroup {
  key: string;
  label: string;
  /** The chats in it are waiting for an answer. */
  needsAnswer: boolean;
  /** The number of chats is always shown, not only while the group is folded. */
  isCounted: boolean;
  entries: ListEntry[];
}

type FindProject = (projectID: string | null) => ProjectRow | undefined;

export function isWaitingForAnswer(chat: Pick<ChatRow, "state">): boolean {
  return chat.state === "approval" || chat.state === "question";
}

/** Projects without a place in the order of their newest chat, then those in `placed`. The chats with no project come last, unless they have a place. */
function groupByProject(entries: ListEntry[], findProject: FindProject, placed: string[]): ChatGroup[] {
  const groups = new Map<string, ChatGroup>();
  const unfiled: ChatGroup = { key: "unfiled", label: "Unfiled", needsAnswer: false, isCounted: false, entries: [] };
  for (const entry of entries) {
    const project = findProject(entry.projectID);
    if (!project) {
      unfiled.entries.push(entry);
      continue;
    }
    const group = groups.get(project.id) ?? { key: project.id, label: project.name, needsAnswer: false, isCounted: false, entries: [] };
    group.entries.push(entry);
    groups.set(project.id, group);
  }
  const all = [...groups.values(), unfiled];
  const withPlace = placed.flatMap(key => all.find(group => group.key === key) ?? []);
  const others = all.filter(group => !withPlace.includes(group));
  const isUnfiledLast = others.includes(unfiled);
  return isUnfiledLast ? [...others.filter(group => group !== unfiled), ...withPlace, unfiled] : [...others, ...withPlace];
}

/** A chat that needs the user comes first. Each state has its chats in the order of the list, the newest first. */
function groupByState(entries: ListEntry[]): ChatGroup[] {
  return [
    { key: "needs-you", label: "Needs you", needsAnswer: true, isCounted: true, entries: entries.filter(isWaitingForAnswer) },
    { key: "working", label: "Working", needsAnswer: false, isCounted: true, entries: entries.filter(entry => entry.state === "starting" || entry.state === "working" || entry.state === "stopping") },
    { key: "idle", label: "Idle", needsAnswer: false, isCounted: true, entries: entries.filter(entry => entry.state === "idle") },
  ];
}

/** By the agent that a chat runs in now, in the order of the names. */
function groupByAgent(entries: ListEntry[]): ChatGroup[] {
  const agents = Object.keys(agentNames) as Agent[];
  const groups = agents.map(agent => ({ key: agent, label: agentNames[agent], needsAnswer: false, isCounted: true, entries: entries.filter(entry => entry.agents[0] === agent) }));
  const others = entries.filter(entry => entry.agents.length === 0);
  return [...groups, { key: "no-agent", label: "No agent", needsAnswer: false, isCounted: true, entries: others }];
}

export function groupChats(entries: ListEntry[], grouping: Grouping, findProject: FindProject, placed: string[]): ChatGroup[] {
  const groups = {
    project: () => groupByProject(entries, findProject, placed),
    agent: () => groupByAgent(entries),
    state: () => groupByState(entries),
    recent: () => [{ key: "recent", label: "Recent", needsAnswer: false, isCounted: false, entries }],
  }[grouping]();
  return groups.filter(group => group.entries.length > 0);
}

/**
 * Moves a section in front of another, or to the end when `before` is null, and returns the places to save. Every section in `shown` gets a
 * place then. One that has a place but no chat to show now stays behind the one it followed.
 */
export function moveGroup(placed: string[], shown: string[], key: string, before: string | null): string[] {
  const moved = shown.filter(other => other !== key);
  moved.splice(before === null ? moved.length : moved.indexOf(before), 0, key);
  placed.forEach((other, index) => {
    if (moved.includes(other)) return;
    moved.splice(index === 0 ? 0 : moved.indexOf(placed[index - 1]) + 1, 0, other);
  });
  return moved;
}
