import { z } from "zod";
import type { LoadedKind, PageEvent } from "$lib/generated/api";
import { pageLog } from "$lib/helper.svelte";
import { describeError, nameOf, ownFile, pageKind, placeOf } from "./pageLines";

/** The same key as in the script of `app.html`. */
const storageKey = "start_problems";

/** What the script of `app.html` keeps of a failure, before the app is there. */
const startProblem = z.object({
  at: z.number(),
  path: z.string(),
  /** The element whose file did not load. */
  element: z.string().nullish(),
  file: z.string().nullish(),
  name: z.unknown().optional(),
  line: z.number().nullish(),
  column: z.number().nullish(),
});
type StartProblem = z.infer<typeof startProblem>;

const loadedKinds: Partial<Record<string, LoadedKind>> = { script: "script", link: "style", img: "picture" };

/** Null for an element that the page can do without, such as its icon. */
function describeElement(element: string, address: string): PageEvent | null {
  const file = ownFile(address);
  const what = element === "link" && !file?.endsWith(".css") ? (file?.endsWith(".js") ? "script" : undefined) : loadedKinds[element];
  return what ? { kind: "not_loaded", what, file } : null;
}

function describeStartProblem({ element, file, name, line, column }: StartProblem): PageEvent | null {
  if (element) return describeElement(element, file ?? "");
  const place = file ? placeOf(file, line ?? 0, column ?? 0) : null;
  return { kind: "error", from: "the page could not start", name: nameOf(name), words: null, places: place ? [place] : [] };
}

/** Takes over from the script of `app.html`. */
function noteStartProblems(): void {
  window.isPageWatched = true;
  const kept = localStorage.getItem(storageKey);
  if (kept === null) return;
  localStorage.removeItem(storageKey);
  const problems = z.array(startProblem).safeParse(JSON.parse(kept));
  for (const problem of problems.data ?? []) {
    const event = describeStartProblem(problem);
    if (event) pageLog.note(event, problem.at, pageKind(problem.path));
  }
}

function noteError(event: Event): void {
  const { target } = event;
  if (target instanceof HTMLElement) {
    const address = target instanceof HTMLLinkElement ? target.href : "src" in target ? String(target.src) : "";
    const lost = describeElement(target.localName, address);
    if (lost) pageLog.note(lost);
    return;
  }
  // The browser reports that a size changed again while it was being looked at as an event with no error. Nothing is wrong then.
  if (event instanceof ErrorEvent && event.error) pageLog.note(describeError("an error that nothing caught", event.error));
}

/** Has every failure of the page noted for the helper's log. */
export function watchPage(): void {
  noteStartProblems();
  // The error of a file that did not load reaches only those that listen on its way down.
  window.addEventListener("error", noteError, { capture: true });
  window.addEventListener("unhandledrejection", event => pageLog.note(describeError("a promise that nothing caught", event.reason)));
  document.fonts.addEventListener("loadingerror", () => pageLog.note({ kind: "not_loaded", what: "font", file: null }));
}
