import type { AgentSetup } from "../../src/lib/messages/replies.ts";

// A made-up set-up in which the agents differ. None of the skills and servers is real.

export const agentSetups: AgentSetup[] = [
  {
    agent: "claude",
    instructions: { path: "~/.claude/CLAUDE.md", state: "ok" },
    skills: ["fold-boat", "light-lamp", "log-tide", "ring-bell", "write-forecast-for-the-harbour"],
    servers: [
      { name: "harbour", from: "agent", has_token: true },
      { name: "tide-tables", from: "agent", has_token: false },
      { name: "weather", from: "agent", has_token: false },
    ],
    has_push_guard: true,
  },
  {
    agent: "codex",
    instructions: { path: "~/.codex/AGENTS.md", state: "differs" },
    skills: ["fold-boat", "light-lamp", "log-tide", "ring-bell"],
    servers: [
      { name: "harbour", from: "jdesk", has_token: true },
      { name: "tide-tables", from: "agent", has_token: false },
      { name: "weather", from: "jdesk", has_token: false },
    ],
    has_push_guard: true,
  },
  {
    agent: "antigravity",
    instructions: { path: "~/.gemini/GEMINI.md", state: "ok" },
    skills: ["fold-boat", "light-lamp", "log-tide"],
    servers: [
      { name: "harbour", from: "jdesk", has_token: true },
      { name: "tide-tables", from: "jdesk", has_token: false },
    ],
    has_push_guard: false,
  },
];
