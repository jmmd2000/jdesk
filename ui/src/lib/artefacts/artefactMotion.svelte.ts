import type { OnNavigate } from "@sveltejs/kit";
import { tick } from "svelte";
import { openArtefact } from "./openArtefact.svelte";

const nameOf = (address: URL | undefined) => address?.searchParams.get("artefact") ?? null;

/** The small picture is in the panel or the thread of the same chat, or in the gallery. */
function isBesidePicture({ from, to }: OnNavigate): boolean {
  return from?.url.pathname === to?.url.pathname || from?.route.id === "/artefacts" || to?.route.id === "/artefacts";
}

/**
 * Lets a small picture of an artefact grow into the open one, and back. The browser draws it, between the page before and the page after.
 * It takes one element of each page by its name, and an artefact can have several pictures. So only the one that was clicked has the name,
 * and only while the artefact is not open.
 */
class ArtefactMotion {
  private movingID = $state<string | null>(null);
  /** The key of the picture that was clicked last. */
  private clicked = $state<string | null>(null);

  startFrom(picture: string | undefined): void {
    this.clicked = picture ?? null;
  }

  pictureName(artefactID: string, picture: string): string | null {
    const isOpen = openArtefact.artefact?.row.id === artefactID;
    return this.movingID === artefactID && this.clicked === picture && !isOpen ? "artefact" : null;
  }

  openName(artefactID: string): string | null {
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
