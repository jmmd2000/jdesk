import type { BeforeNavigate } from "@sveltejs/kit";
import { updated } from "$app/state";
import { isAddingFiles } from "$lib/composer/drafts.svelte";

/** A page that was loaded less than this long ago has the newest build already, and would load again and again. */
const justLoaded = 10_000;

/** Finds out whether the helper has another build of the interface by now. A page that the helper refuses is then loaded again at once. */
export async function lookForOtherBuild(isRefused: boolean): Promise<void> {
  const isOther = await updated.check();
  if (isOther && isRefused && performance.now() > justLoaded) location.reload();
}

/** Has a click on a link load the other build with the page that it leads to. */
export function loadOtherBuild({ type, to, willUnload, cancel }: BeforeNavigate): void {
  if (!updated.current || type !== "link" || !to || willUnload || isAddingFiles()) return;
  cancel();
  location.href = to.url.href;
}
