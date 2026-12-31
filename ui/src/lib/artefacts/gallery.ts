import type { Artefact } from "$lib/data/rowStore";
import type { ChatRow, ProjectRow } from "$lib/messages/rows";

export interface ProjectArtefacts {
  key: string;
  name: string;
  items: { artefact: Artefact; chat: ChatRow }[];
}

/** Artefacts by project, in the order given. Projects are in the order of their first artefact, and those with no project are last. */
export function groupByProject(artefacts: Artefact[], chats: ChatRow[], projects: ProjectRow[]): ProjectArtefacts[] {
  const groups = new Map<string, ProjectArtefacts>();
  const unfiled: ProjectArtefacts = { key: "unfiled", name: "Unfiled", items: [] };
  for (const artefact of artefacts) {
    const chat = chats.find(candidate => candidate.id === artefact.row.chat_id);
    if (!chat) continue;
    const project = projects.find(candidate => candidate.id === chat.project_id);
    const group = project ? (groups.get(project.id) ?? { key: project.id, name: project.name, items: [] }) : unfiled;
    group.items.push({ artefact, chat });
    if (project) groups.set(project.id, group);
  }
  return [...groups.values(), unfiled].filter(group => group.items.length > 0);
}
