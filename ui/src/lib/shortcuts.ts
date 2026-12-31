interface Shortcut {
  /** As the browser names it. */
  key: string;
  hasControl?: boolean;
  hasAlt?: boolean;
}

/** Every key that does something from anywhere, or in the message box. The keys are read from here, and so is the list of them. */
const shortcuts = {
  search: { key: "k", hasControl: true },
  nextChat: { key: "ArrowDown", hasAlt: true },
  previousChat: { key: "ArrowUp", hasAlt: true },
  nextWaitingChat: { key: "n", hasAlt: true },
  allow: { key: "y" },
  deny: { key: "n" },
  files: { key: "@" },
  commands: { key: "/" },
  lastMessage: { key: "ArrowUp" },
  dropLastMessage: { key: "ArrowDown" },
  leaveBox: { key: "Escape" },
  list: { key: "?" },
} satisfies Record<string, Shortcut>;

export type ShortcutName = keyof typeof shortcuts;

export const shortcutRows: { label: string; names: ShortcutName[] }[] = [
  { label: "Search", names: ["search"] },
  { label: "Next chat", names: ["nextChat"] },
  { label: "Previous chat", names: ["previousChat"] },
  { label: "Next chat that needs you", names: ["nextWaitingChat"] },
  { label: "Allow, deny", names: ["allow", "deny"] },
  { label: "Files, commands", names: ["files", "commands"] },
  { label: "Last message, empty box", names: ["lastMessage", "dropLastMessage"] },
  { label: "Leave the message box", names: ["leaveBox"] },
  { label: "Shortcuts", names: ["list"] },
];

type PressedKeys = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;

export function isShortcut(event: PressedKeys, name: ShortcutName): boolean {
  const { key, hasControl = false, hasAlt = false }: Shortcut = shortcuts[name];
  if (event.key.toLowerCase() !== key.toLowerCase()) return false;
  // Shift is part of typing a key such as `?`. With Alt it makes another shortcut, which can be the browser's.
  return (event.ctrlKey || event.metaKey) === hasControl && event.altKey === hasAlt && !(hasAlt && event.shiftKey);
}

const keyNames: Record<string, string> = { ArrowDown: "↓", ArrowUp: "↑", Escape: "Esc" };

/** The keys as they are shown, such as "Ctrl K". */
export function shortcutLabel(name: ShortcutName): string {
  const { key, hasControl, hasAlt }: Shortcut = shortcuts[name];
  return [hasControl && "Ctrl", hasAlt && "Alt", keyNames[key] ?? key.toUpperCase()].filter(part => typeof part === "string").join(" ");
}
