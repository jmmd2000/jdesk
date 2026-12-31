import type { BackgroundReply, BackupState, Settings, SettingsGetReply } from "../../src/lib/generated/api.ts";
import { homeFolder } from "./agents.ts";
import { ApiError } from "./apiError.ts";

// The settings that the pages share. The variable for the sleep of a chat is set, as on a PC where someone tries that out.

const backupTime = 2_500;

let settings: Settings = {
  ...{ new_chat: { model: null, effort: null, mode: "ask" }, summaries: { is_on: true, model: { agent: "claude", model: "haiku" }, is_automatic: false } },
  ...{ backup: { is_on: true }, idle_minutes: null, live_limit: null, read_older_chats: null, subagents_in_other_agents: null },
  ...{ keep_awake: true, alerts: { needs_answer: true, finished: true, failed: true } },
};

let backup: BackupState = {
  ...{ folder: `${homeFolder}/backups`, is_elsewhere: true, variable: null, is_there: true, bytes: 1_840 * 1024 ** 2, free_bytes: 412 * 1024 ** 3 },
  ...{ last_at: Date.now() - 2 * 3_600_000, failed_at: null, problem: null, is_running: false },
};

export function readSettings(): SettingsGetReply {
  return {
    settings,
    idle_minutes: { value: 30, variable: "JDESK_IDLE_MINUTES" },
    live_limit: { value: settings.live_limit ?? 3, variable: null },
    older_chats: { done: 120, total: 292 },
    backup,
  };
}

export function saveSettings(changed: Settings): void {
  settings = changed;
}

/** A folder with "gone" in its name is missing from then on, and one with "photos" is refused. */
export function setBackupFolder(folder: string | null): string | null {
  if (folder?.includes("photos")) throw new ApiError("backup_folder_refused", "It holds other files. Name a new folder or an empty one");
  const old = backup.folder;
  const isThere = !folder?.includes("gone");
  backup = { ...backup, folder: folder ?? `${homeFolder}/.local/share/jdesk/backups/daily`, is_elsewhere: folder !== null, is_there: isThere };
  backup = { ...backup, free_bytes: isThere ? 412 * 1024 ** 3 : null, bytes: 0, last_at: null, failed_at: null, problem: null };
  return old === backup.folder ? null : old;
}

export function backUp(tell: () => void): void {
  backup = { ...backup, is_running: true };
  tell();
  setTimeout(() => {
    const problem = backup.is_there ? null : `the backup folder ${backup.folder} isn't there. Is its drive gone?`;
    const made = { bytes: 1_840 * 1024 ** 2, last_at: Date.now(), failed_at: null };
    backup = { ...backup, is_running: false, problem, ...(problem === null ? made : { failed_at: Date.now() }) };
    tell();
  }, backupTime);
}

/** One folder can be opened by another account. */
export function backupAccess(): string[] {
  return backup.folder.includes("shared") ? ["PC\\Keeper", "BUILTIN\\Users"] : [];
}

const backgroundTime = 1_500;
let background: BackgroundReply = { is_on: false, problem: null };
let timesOn = 0;

export function readBackground(): BackgroundReply {
  return background;
}

/** The second time that it is turned on, the task fails. */
export async function turnBackground(isOn: boolean): Promise<BackgroundReply> {
  await new Promise(resolve => setTimeout(resolve, backgroundTime));
  if (isOn) timesOn += 1;
  const problem = isOn && timesOn === 2 ? "There is no distribution with the supplied name. Error code: Wsl/Service/WSL_E_DISTRO_NOT_FOUND" : null;
  background = { is_on: isOn, problem };
  return background;
}
