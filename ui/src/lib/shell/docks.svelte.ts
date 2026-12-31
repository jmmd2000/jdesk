import type { Component } from "svelte";
import ChatsPanel from "./ChatsPanel.svelte";

export type DockSide = "left" | "bottom" | "right";

interface DockState {
  isOpen: boolean;
  panels: Component[];
}

/** Which docks are open, and the panels in each, in order. */
export const docks: Record<DockSide, DockState> = $state({
  left: { isOpen: true, panels: [ChatsPanel] },
  bottom: { isOpen: false, panels: [] },
  right: { isOpen: false, panels: [] },
});
