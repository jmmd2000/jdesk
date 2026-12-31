import type { OnNavigate } from "@sveltejs/kit";
import { tick } from "svelte";

const nameOf = (address: URL | undefined) => address?.searchParams.get("artefact") ?? null;

/** The small picture is in the panel of the same chat, or in the gallery. */
function isBesidePicture({ from, to }: OnNavigate): boolean {
  return from?.url.pathname === to?.url.pathname || from?.route.id === "/artefacts" || to?.route.id === "/artefacts";
}

/** Lets the small picture of an artefact grow into the open one, and back. The browser draws it, between the page before and the page after. */
class ArtefactMotion {
  private movingID = $state<string | null>(null);

  /** What the small picture and the open artefact are both called while they are one and the same. */
  transitionName(artefactID: string): string | null {
    return this.movingID === artefactID ? "artefact" : null;
  }

  /** Runs for each navigation. One that doesn't open or close an artefact is left alone, and so is every one with reduced motion. */
  follow(navigation: OnNavigate): Promise<void> | undefined {
    const before = nameOf(navigation.from?.url);
    const after = nameOf(navigation.to?.url);
    const isStill = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const isMove = (before === null) !== (after === null) && isBesidePicture(navigation);
    if (!isMove || isStill || !("startViewTransition" in document)) return undefined;
    this.movingID = before ?? after;
    return new Promise(goOn => {
      const transition = document.startViewTransition(async () => {
        goOn();
        // It fails when another navigation takes the place of this one.
        await navigation.complete.catch(() => undefined);
        await tick();
      });
      // It is skipped when the window is hidden, or when the page is left meanwhile. The page after shows all the same.
      transition.ready.catch(() => undefined);
      void transition.finished.finally(() => (this.movingID = null));
    });
  }
}

export const artefactMotion = new ArtefactMotion();
