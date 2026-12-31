import { tick } from "svelte";
import { openArtefact } from "$lib/artefacts/openArtefact.svelte";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import { screen } from "$lib/screen.svelte";
import { helperSettings } from "$lib/settings/savedSettings.svelte";
import { findDock, isDockShown, readLayout, savedPart, setFolded, type DockSide, type Layout, type PanelID } from "./layout";

const retryDelay = 5_000;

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
  private readonly saved = $derived(readLayout(helper.rows.layout?.layout ?? null, absentPanels()));
  /** The panel that was moved last here. It is drawn with a short movement. */
  landed = $state.raw<PanelID | null>(null);
  /** The panels opened by hand beside an open artefact. They are folded there to make room, and the saved layout doesn't change. */
  private openedBeside = $state.raw<PanelID[]>([]);
  /** The dock that an open artefact makes wide. */
  readonly wideDock = $derived.by((): DockSide | null => {
    if (screen.isPhone || !openArtefact.artefact) return null;
    const side = findDock(this.current, "artefacts");
    const isInView = isDockShown(this.current, side) && !this.current.hidden.includes("artefacts") && !this.current.folded.includes("artefacts");
    return isInView ? side : null;
  });

  /** Shows a layout without saving it, as while a dock is dragged wider. `change` saves the last one. */
  preview(update: (layout: Layout) => Layout): void {
    this.unsaved = update(this.current);
  }

  get current(): Layout {
    return this.unsaved ?? this.saved;
  }

  /** False until the helper was asked for the layout. Panels drawn before that could jump. */
  get isLoaded(): boolean {
    return this.unsaved !== null || helper.rows.layout !== undefined;
  }

  /** Whether a panel gives its room to an artefact that is open in the same dock. The chat list can shrink, so it stays. */
  private makesRoom(panel: PanelID): boolean {
    return panel !== "artefacts" && panel !== "chats" && this.wideDock !== null && this.wideDock === findDock(this.current, panel);
  }

  isFolded(panel: PanelID): boolean {
    return this.makesRoom(panel) ? !this.openedBeside.includes(panel) : this.current.folded.includes(panel);
  }

  setFolded(panel: PanelID, isFolded: boolean): void {
    if (!this.makesRoom(panel)) return this.change(layout => setFolded(layout, panel, isFolded));
    const others = this.openedBeside.filter(other => other !== panel);
    this.openedBeside = isFolded ? others : [...others, panel];
  }

  change(update: (layout: Layout) => Layout): void {
    const layout = update(this.current);
    if (layout === this.current && this.unsaved === null) return;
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
