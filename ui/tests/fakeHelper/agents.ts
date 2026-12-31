import type { AgentChoice, FolderInspection } from "../../src/lib/messages/replies.ts";
import type { Agent, ApprovalOption, Mode } from "../../src/lib/messages/rows.ts";

// What each made-up agent offers, and what the made-up folders make it run.

export const homeFolder = "/home/keeper";

export const modes: Record<Agent, Mode[]> = {
  claude: [
    { value: "default", name: "Manual" },
    { value: "acceptEdits", name: "Accept edits" },
    { value: "plan", name: "Plan" },
    { value: "auto", name: "Auto" },
  ],
  codex: [
    { value: "read-only", name: "Read-only" },
    { value: "workspace-write", name: "Workspace access" },
    { value: "agent", name: "Auto review" },
  ],
  antigravity: [],
};

export const approvalOptions: Record<Agent, ApprovalOption[]> = {
  claude: [
    { optionId: "allow-once", name: "Yes", kind: "allow_once" },
    { optionId: "allow-with-updates", name: "Yes, allow all edits during this session", kind: "allow_always" },
    { optionId: "reject", name: "No", kind: "reject_once" },
  ],
  codex: [
    { optionId: "allow_once", name: "Yes, proceed", kind: "allow_once" },
    { optionId: "allow_for_session", name: "Yes, and don't ask again for this command", kind: "allow_always" },
    { optionId: "cancel", name: "No, and tell Codex what to do differently", kind: "reject_once" },
  ],
  antigravity: [
    { optionId: "allow", name: "Allow", kind: "allow_once" },
    { optionId: "deny", name: "Deny", kind: "reject_once" },
  ],
};

export const agentChoices: AgentChoice[] = [
  { agent: "claude", is_available: true, modes: modes.claude, mode: "default" },
  { agent: "codex", is_available: true, modes: modes.codex, mode: "read-only" },
  { agent: "antigravity", is_available: false, modes: [], mode: null },
];

/** The one folder that makes an agent run something. */
export const riskyFolder = `${homeFolder}/orchard`;

export function inspectFolder(folder: string, agent: Agent): FolderInspection {
  if (folder !== riskyFolder || agent !== "claude") return { folder, runs: [], listed: "nothing" };
  return {
    folder,
    runs: [
      { kind: "hook", runs: "node scripts/count-baskets.js", file: ".claude/settings.json" },
      { kind: "mcp_server", runs: "npx orchard-weather --station 4", file: ".mcp.json" },
    ],
    listed: "hook-and-server",
  };
}
