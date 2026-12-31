import { tick } from "svelte";
import { innerWidth } from "svelte/reactivity/window";
import { openArtefact } from "$lib/artefacts/openArtefact.svelte";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import { screen } from "$lib/screen.svelte";
import { helperSettings } from "$lib/settings/savedSettings.svelte";
import { filledPanels, offeredChatPanels } from "./chatContent.svelte";
import {
  fitColumns,
  findDock,
  isDockShown,
  panelIDs,
  readLayout,
  savedPart,
  setDockOpen,
  setFolded,
  showPanel,
  type ColumnWidths,
  type DockSide,
  type Layout,
  type PanelID,
  type ShownColumns,
} from "./layout";
import { openChat } from "./openChat.svelte";
import { chatPanels, emptyPanels } from "./panelContent";

const retryDelay = 5_000;

/** The panels that the helper has nothing for. */
function absentPanels(): PanelID[] {
  const absent: PanelID[] = [];
  if (!helper.offers("subagents")) absent.push("subagents");
  if (!helper.offers("summaries") || !helperSettings.hasSummaries) absent.push("summary");
  if (!helper.offers("chatServers")) absent.push("mcp");
  return absent;
}

/** The layout of the panels. A change shows at once, and the helper keeps it for every window. */
class PanelLayout {
  /** The newest change made here, until the helper has it. */
  private unsaved = $state.raw<Layout | null>(null);
  private readonly saved = $derived(readLayout(helper.rows.layout?.layout ?? null));
  /** The empty panels that were opened by hand, and in which chat. They are left out again in another one. */
  private asked = $state.raw<{ chatID: string | undefined; panels: PanelID[] }>({ chatID: undefined, panels: [] });
  /** As text, because an equal text changes nothing that is drawn. */
  private readonly absentNames = $derived.by(() => {
    const chat = openChat.row;
    const asked = this.asked.chatID === chat?.id ? this.asked.panels : [];
    return [...absentPanels(), ...emptyPanels(chat ? filledPanels(chat) : null, asked)].join();
  });
  readonly current: Layout = $derived.by(() => {
    const absent = this.absentNames.split(",");
    return { ...(this.unsaved ?? this.saved), absent: panelIDs.filter(panel => absent.includes(panel)) };
  });
  /** The panel that was moved last here. It is drawn with a short movement. */
  landed = $state.raw<PanelID | null>(null);
  /** An open artefact stands beside the chat, and the right dock makes room for it. A phone gives it a screen of its own. */
  readonly hasArtefact = $derived(!screen.isPhone && openArtefact.isWanted);
  readonly shownColumns: ShownColumns = $derived({ hasLeft: this.isDockInView("left"), side: this.sideColumn() });
  readonly widths: ColumnWidths = $derived(fitColumns(this.current, innerWidth.current ?? 0, this.shownColumns));

  private sideColumn(): "right" | "artefact" | null {
    if (this.hasArtefact) return "artefact";
    // In a narrow window the right dock lies under the main area.
    return this.isDockInView("right") && !screen.isNarrow ? "right" : null;
  }

  /** A column is dragged wider or narrower. A page in a frame would take the pointer then. */
  isResizing = $state(false);

  isDockInView(side: DockSide): boolean {
    if (side === "right" && this.hasArtefact) return false;
    return isDockShown(this.current, side);
  }

  /** Shows a panel, also one that is empty in the open chat. A panel in the right dock takes the place of an open artefact. */
  show(panel: PanelID): void {
    this.ask(panel);
    if (findDock(this.current, panel) === "right" && this.hasArtefact) void openArtefact.close();
    this.change(layout => showPanel(layout, panel));
  }

  /** Opens or closes a dock. The right one takes its place back from an open artefact. */
  toggleDock(side: DockSide): void {
    const isOpen = this.isDockInView(side);
    if (side === "right" && this.hasArtefact) void openArtefact.close();
    this.change(layout => setDockOpen(layout, side, !isOpen));
  }

  /** Shows a layout without saving it, as while a dock is dragged wider. `change` saves the last one. */
  preview(update: (layout: Layout) => Layout): void {
    this.unsaved = update(this.current);
  }

  /** The panels to choose from. */
  get offered(): PanelID[] {
    const absent = absentPanels();
    const ofChat = offeredChatPanels();
    return panelIDs.filter(panel => !absent.includes(panel) && (ofChat.includes(panel) || !chatPanels.some(chatPanel => chatPanel === panel)));
  }

  isShown(panel: PanelID): boolean {
    return !this.current.hidden.includes(panel) && !this.current.absent.includes(panel);
  }

  /** Lets an empty panel show in the open chat. */
  ask(panel: PanelID): void {
    const chatID = openChat.row?.id;
    const others = this.asked.chatID === chatID ? this.asked.panels : [];
    this.asked = { chatID, panels: [...others, panel] };
  }

  /** False until the helper was asked for the layout. Panels drawn before that could jump. */
  get isLoaded(): boolean {
    return this.unsaved !== null || helper.rows.layout !== undefined;
  }

  isFolded(panel: PanelID): boolean {
    return this.current.folded.includes(panel);
  }

  setFolded(panel: PanelID, isFolded: boolean): void {
    this.change(layout => setFolded(layout, panel, isFolded));
  }

  change(update: (layout: Layout) => Layout): void {
    const before = this.current;
    const layout = update(before);
    if (layout === before && this.unsaved === null) return;
    this.unsaved = layout;
    void this.save(layout);
  }

  /** Moves a panel. It is drawn anew in another dock, so focus goes back to its handle. */
  async move(panel: PanelID, update: (layout: Layout) => Layout): Promise<void> {
    this.landed = panel;
    this.change(update);
    await tick();
    document.querySelector<HTMLElement>(`[data-panel="${panel}"] [data-grip]`)?.focus();
  }

  /**
   * The new row arrives before the reply, so the panels don't jump back in between. With no connection the change stays in this
   * window and is sent again later. One that the helper refuses is taken back.
   */
  private async save(layout: Layout): Promise<void> {
    try {
      await helper.actions.saveLayout(savedPart(layout));
    } catch (error) {
      if (error instanceof ConnectionLostError) {
        setTimeout(() => {
          if (this.unsaved === layout) void this.save(layout);
        }, retryDelay);
        return;
      }
      console.warn("The layout is not saved", error);
    }
    if (this.unsaved === layout) this.unsaved = null;
  }
}

export const panelLayout = new PanelLayout();
