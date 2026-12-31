import type { Agent, AgentChoice, FolderInspectReply, OptionChoice, SessionOptions, SlashCommand } from "../../src/lib/generated/api.ts";
import type { ApprovalOption } from "../../src/lib/messages/rows.ts";

// What each made-up agent offers, and what the made-up folders make it run.

export const homeFolder = "/home/keeper";

/** One option of a session, in the shape ACP gives it. */
interface ConfigOption {
  id: string;
  currentValue: string;
  options: OptionChoice[];
}

/** Each agent calls its effort option something else. */
const effortIDs: Record<Agent, string> = { claude: "effort", codex: "reasoning_effort", antigravity: "thought_level" };

const configOptions: Record<Agent, ConfigOption[]> = {
  claude: [
    {
      id: "model",
      currentValue: "opus",
      options: [
        { value: "opus", name: "Opus 5.6" },
        { value: "sonnet", name: "Sonnet 5.6" },
        { value: "haiku", name: "Haiku 5.5" },
      ],
    },
    {
      id: "effort",
      currentValue: "high",
      options: [
        { value: "low", name: "Low" },
        { value: "medium", name: "Medium" },
        { value: "high", name: "High" },
        { value: "xhigh", name: "Xhigh" },
        { value: "max", name: "Max" },
      ],
    },
    {
      id: "mode",
      currentValue: "default",
      options: [
        { value: "default", name: "Manual" },
        { value: "acceptEdits", name: "Accept edits" },
        { value: "plan", name: "Plan" },
        { value: "auto", name: "Auto" },
      ],
    },
  ],
  codex: [
    {
      id: "model",
      currentValue: "gpt-5-codex",
      options: [
        { value: "gpt-5-codex", name: "GPT-5 Codex" },
        { value: "gpt-5", name: "GPT-5" },
      ],
    },
    {
      id: "reasoning_effort",
      currentValue: "medium",
      options: [
        { value: "low", name: "Low" },
        { value: "medium", name: "Medium" },
        { value: "high", name: "High" },
      ],
    },
    {
      id: "mode",
      currentValue: "read-only",
      options: [
        { value: "read-only", name: "Read-only" },
        { value: "workspace-write", name: "Workspace access" },
        { value: "agent", name: "Auto review" },
      ],
    },
  ],
  antigravity: [
    {
      id: "model",
      currentValue: "gemini-3-pro",
      options: [
        { value: "gemini-3-pro", name: "Gemini 3 Pro" },
        { value: "claude-sonnet-5-6", name: "Sonnet 5.6" },
      ],
    },
    {
      id: "thought_level",
      currentValue: "high",
      options: [
        { value: "low", name: "Low" },
        { value: "high", name: "High" },
      ],
    },
    {
      id: "mode",
      currentValue: "default",
      options: [
        { value: "default", name: "Default" },
        { value: "accept-edits", name: "Accept edits" },
        { value: "auto", name: "Auto" },
        { value: "plan", name: "Plan" },
      ],
    },
  ],
};

function findOption(agent: Agent, id: string): ConfigOption {
  const option = configOptions[agent].find(candidate => candidate.id === id);
  if (!option) throw new Error(`${agent} has no option ${id}`);
  return option;
}

/** What an agent's session offers, with one name for each option. */
export function sessionOptions(agent: Agent): SessionOptions {
  return { models: findOption(agent, "model").options, efforts: findOption(agent, effortIDs[agent]).options, modes: findOption(agent, "mode").options };
}

/** What a new session of an agent starts with. */
export function firstChoices(agent: Agent): { model: string; effort: string; mode: string } {
  return { model: findOption(agent, "model").currentValue, effort: findOption(agent, effortIDs[agent]).currentValue, mode: findOption(agent, "mode").currentValue };
}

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

export const commands: Record<Agent, SlashCommand[]> = {
  claude: [
    { name: "compact", description: "Shorten the chat so far and keep a summary", source: "agent", input: { hint: "[what to keep]" } },
    { name: "code-review", description: "Review the changes for mistakes", source: "agent", input: null },
    { name: "init", description: "Write a file that describes the project", source: "agent", input: null },
    { name: "log-tide", description: "Write today's tides to the log, with the height at each station and the time of the next high water", source: "user", input: null },
    { name: "boats:fold", description: "Fold a paper boat from a sheet of any size", source: "plugin", input: null },
    { name: "review", description: "Review a pull request", source: "agent", input: { hint: "[number]" } },
  ],
  codex: [
    { name: "plan", description: "Turn plan mode on", source: "agent", input: null },
    { name: "mcp", description: "Show the MCP servers, or connect them again", source: "agent", input: { hint: "[reconnect]" } },
    { name: "skills", description: "List the skills", source: "agent", input: null },
  ],
  antigravity: [
    { name: "goal", description: "Run until a goal is reached", source: "agent", input: null },
    { name: "compact", description: "Shorten the chat so far", source: "agent", input: null },
  ],
};

export const agentChoices: AgentChoice[] = (["claude", "codex", "antigravity"] as const).map(agent => ({
  agent,
  is_available: true,
  problem: null,
  plan: agent === "claude" ? "Claude Pro" : null,
  version: { claude: "2.1.355", codex: "0.180.0", antigravity: null }[agent],
  tested_version: null,
  is_signed_in: agent !== "codex",
  sign_in_command: { claude: "claude auth login", codex: "codex login", antigravity: "agy" }[agent],
  options: sessionOptions(agent),
  commands: commands[agent],
  ...firstChoices(agent),
}));

/** The folders that make an agent run something. The second one has a long list. */
const riskyFolder = `${homeFolder}/orchard`;
const busyFolder = `${homeFolder}/granary`;

export function inspectFolder(folder: string, agent: Agent): FolderInspectReply {
  if (folder === busyFolder && agent === "claude") {
    const runs = Array.from({ length: 30 }, (_, index) => ({ kind: "hook" as const, runs: `node scripts/count-sacks.js --row ${index + 1}`, file: ".claude/settings.json" }));
    return { folder, runs, listed: "thirty-hooks" };
  }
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
