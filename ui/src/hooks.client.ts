import { keepDrafts } from "$lib/composer/drafts.svelte";
import { keepPageSecret } from "$lib/data/signIn";

export function init(): void {
  keepPageSecret();
  keepDrafts();
}
