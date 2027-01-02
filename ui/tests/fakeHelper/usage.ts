import type { ChatUsage, QuotaMeter, UsageGetReply } from "../../src/lib/generated/api.ts";
import { chatIDs } from "./chats.ts";

// Made-up plan figures, in the shape each agent gives them: two windows, a pool of credits beside a window, and two pools with two windows each.

const hour = 3_600_000;
const day = 24 * hour;

function quota(now: number): QuotaMeter[] {
  const antigravity = { agent: "antigravity", state: null, seen_at: now - 9 * 60_000 } as const;
  const claude = { agent: "claude", pool: "plan", state: "available", seen_at: now - 60_000 } as const;
  const codex = { agent: "codex", seen_at: now - 4 * 60_000 } as const;
  return [
    { ...claude, meter: "five_hour", label: "5-hour limit", window: "PT5H", used_percent: 92, resets_at: now + 2 * hour },
    { ...claude, meter: "seven_day", label: "Weekly limit", window: "P7D", used_percent: 64, resets_at: now + 4 * day },
    { ...claude, pool: "extra_usage", meter: "", label: "Extra usage", window: null, used_percent: null, resets_at: null, state: "unavailable" },
    { ...codex, pool: "codex", meter: "primary", label: "30d limit", window: "P30D", used_percent: 41, resets_at: now + 14 * day, state: null },
    { ...codex, pool: "credits", meter: "", label: "Credits", window: null, used_percent: null, resets_at: null, state: "exhausted" },
    { ...antigravity, pool: "Gemini Models", meter: "Weekly Limit", label: "Weekly Limit", window: "P7D", used_percent: 15, resets_at: now + 3 * day },
    { ...antigravity, pool: "Gemini Models", meter: "Five Hour Limit", label: "Five Hour Limit", window: "PT5H", used_percent: 27, resets_at: now + 2 * hour },
    { ...antigravity, pool: "Claude and GPT models", meter: "Weekly Limit", label: "Weekly Limit", window: "P7D", used_percent: 50, resets_at: now + 3 * day },
    { ...antigravity, pool: "Claude and GPT models", meter: "Five Hour Limit", label: "Five Hour Limit", window: "PT5H", used_percent: 100, resets_at: now + 2 * hour },
  ];
}

const chatUsages: Record<string, ChatUsage> = {
  [chatIDs.tideAlerts]: {
    context_used: 152_000,
    context_size: 400_000,
    tokens: [
      { agent: "claude", input: 84_210, cached: 1_912_400, output: 38_640 },
      { agent: "codex", input: 61_420, cached: 214_300, output: 4_180 },
    ],
  },
  [chatIDs.liveTurn]: { context_used: 21_300, context_size: 200_000, tokens: [{ agent: "claude", input: 12_480, cached: 96_200, output: 5_310 }] },
};

const noUsage: ChatUsage = { context_used: null, context_size: null, tokens: [] };

export function readUsage(chatID: string | null, now: number): UsageGetReply {
  return { quota: quota(now), chat: chatID === null ? null : (chatUsages[chatID] ?? noUsage) };
}
