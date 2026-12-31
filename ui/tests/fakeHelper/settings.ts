import type { Settings, SettingsGetReply } from "../../src/lib/generated/api.ts";
import { homeFolder } from "./agents.ts";

// The settings that the pages share. The variable for the sleep of a chat is set, as on a PC where someone tries that out.

let settings: Settings = {
  new_chat: { model: null, effort: null, mode: "ask" },
  idle_minutes: null,
  live_limit: null,
  keep_awake: true,
  alerts: { needs_answer: true, finished: true, failed: true },
};

export function readSettings(now: number): SettingsGetReply {
  return {
    settings,
    idle_minutes: { value: 30, variable: "JDESK_IDLE_MINUTES" },
    live_limit: { value: settings.live_limit ?? 3, variable: null },
    backup: { folder: `${homeFolder}/backups`, is_elsewhere: true, free_bytes: 412 * 1024 ** 3, last_at: now - 2 * 3_600_000, failed_at: null },
  };
}

export function saveSettings(changed: Settings): void {
  settings = changed;
}
