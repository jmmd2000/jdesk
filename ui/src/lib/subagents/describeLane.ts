import { chatTitle } from "$lib/chats/labels";
import { subagentLine, subagentTitle, type Lane } from "$lib/chats/lanes";
import { childModel, subagentModel } from "./childModel";

/** What the thread and the panel say of a lane that is closed. */
export function describeLane(lane: Lane): { title: string; model: string; line: string } {
  if (lane.type === "child") return { title: chatTitle(lane.chat), model: childModel(lane.chat), line: lane.chat.activity ?? "" };
  const { agent, subagent, work } = lane;
  return { title: subagentTitle(subagent, work), model: subagentModel(agent, subagent.model, subagent.effort), line: subagentLine(subagent, work) };
}
