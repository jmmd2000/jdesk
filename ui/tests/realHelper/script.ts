import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import type { JsonValue } from "../../src/lib/generated/api.ts";

// What the helper's fake agent does. It reads its script from `fake-agent.json` in the chat's folder, and `crates/fake-agent` says what each
// step means.

export type Step = "wait_for_cancel" | Record<string, JsonValue>;

export interface Script {
  commands?: { name: string; description: string }[];
  /** What each prompt does, by its text. */
  prompts: Record<string, Step[]>;
  /** The sessions that other programs made. */
  sessions?: Session[];
  /** The agents that give a session's history without opening it. */
  reads_sessions?: string[];
  /** What any other prompt does. */
  other_prompts?: Step[];
}

/** A session that another program made. */
export interface Session {
  id: string;
  agent: string;
  folder: string;
  title: string;
  updated_at: string;
  /** Its history. */
  updates: JsonValue[];
  /** The agent can't read it, for a reason of its own. */
  is_broken?: boolean;
}

/** A message of a session's history. */
export function messageChunk(role: "user" | "agent", messageId: string, text: string): JsonValue {
  return { sessionUpdate: `${role}_message_chunk`, messageId, content: { type: "text", text } };
}

export function update(sessionUpdate: string, fields: Record<string, JsonValue>): Step {
  return { update: { sessionUpdate, ...fields } };
}

export function says(text: string): Step {
  return update("agent_message_chunk", { content: { type: "text", text } });
}

/** Says a text a few words at a time. */
export function types(text: string, pause = 40): Step[] {
  return (text.match(/\S+\s*/g) ?? []).flatMap(word => [says(word), wait(pause)]);
}

export function wait(milliseconds: number): Step {
  return { wait: milliseconds };
}

export function ends(stopReason = "end_turn"): Step {
  return { end: { stopReason } };
}

/** A tool call that takes some milliseconds. */
export function call(id: string, fields: Record<string, JsonValue>, milliseconds = 0): Step[] {
  return [update("tool_call", { toolCallId: id, status: "in_progress", ...fields }), wait(milliseconds), update("tool_call_update", { toolCallId: id, status: "completed" })];
}

/** Changes a file. `before` is null for a new one. */
export function edits(id: string, file: string, before: string | null, after: string): Step[] {
  return call(id, { kind: "edit", title: `Edit ${path.basename(file)}`, locations: [{ path: file }], content: [{ type: "diff", path: file, oldText: before, newText: after }] });
}

/** Asks to run a command, waits for the answer and says it. */
export function asksToRun(id: string, command: string): Step[] {
  return [
    update("tool_call", { toolCallId: id, status: "pending", kind: "execute", title: command, rawInput: { command } }),
    {
      ask: {
        method: "session/request_permission",
        params: {
          toolCall: { toolCallId: id },
          options: [
            { optionId: "yes", name: "Yes", kind: "allow_once" },
            { optionId: "no", name: "No", kind: "reject_once" },
          ],
        },
      },
    },
    update("tool_call_update", { toolCallId: id, status: "completed" }),
  ];
}

export function asksQuestion(message: string, requestedSchema: JsonValue): Step {
  return { ask: { method: "elicitation/create", params: { message, requestedSchema } } };
}

/** Starts a subagent in another agent. The first one that is started is `$1` in `waitsFor`, the second one `$2`. */
export function startsSubagent(agent: string, title: string, prompt: string): Step {
  return { call_tool: { tool: "start_subagent", arguments: { agent, title, prompt } } };
}

/** Waits for subagents in other agents and says what came of them. */
export function waitsFor(...ids: string[]): Step {
  return { call_tool: { tool: "wait_for_subagents", arguments: { ids } } };
}

/** Writes a file in the chat's artefacts folder. */
export function writesArtefact(file: string, text: string): Step {
  return { write_artefact: { path: file, text } };
}

/** Makes a folder for chats, with the script in it. */
export function writeFolder(parent: string, name: string, script: Script): string {
  const folder = path.join(parent, name);
  mkdirSync(folder, { recursive: true });
  writeFileSync(path.join(folder, "fake-agent.json"), JSON.stringify(script));
  return folder;
}
