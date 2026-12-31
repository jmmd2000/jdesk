import { tick } from "svelte";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import { readLayout, type Layout, type PanelID } from "./layout";

const retryDelay = 5_000;

/** The layout of the panels. A change shows at once, and the helper keeps it for every window. */
class PanelLayout {
  /** The newest change made here, until the helper has it. */
  private unsaved = $state.raw<Layout | null>(null);
  private readonly saved = $derived(readLayout(helper.rows.layout?.layout ?? null));
  /** The panel that was moved last here. It is drawn with a short movement. */
  landed = $state.raw<PanelID | null>(null);

  get current(): Layout {
    return this.unsaved ?? this.saved;
  }

  /** False until the helper was asked for the layout. Panels drawn before that could jump. */
  get isLoaded(): boolean {
    return this.unsaved !== null || helper.rows.layout !== undefined;
  }

  change(update: (layout: Layout) => Layout): void {
    const layout = update(this.current);
    if (layout === this.current) return;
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
      await helper.actions.saveLayout(layout);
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
