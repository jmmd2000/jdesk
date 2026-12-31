<script lang="ts">
  import type { Snippet } from "svelte";
  import type { ArtefactRow } from "$lib/messages/rows";
  import { screen } from "$lib/screen.svelte";
  import { revealPanel } from "$lib/shell/layout";
  import { panelLayout } from "$lib/shell/panelLayout.svelte";
  import { artefactAddress } from "./artefactAddress";

  interface Props {
    artefact: ArtefactRow;
    /** Left out, the link follows the newest version. */
    position?: number;
    isCurrent?: boolean;
    /** Going back skips the version that was shown before. */
    replacesState?: boolean;
    children: Snippet;
  }

  /** Opens an artefact beside its chat. The panel it opens in is brought back if it is hidden or folded. */
  let { artefact, position, isCurrent = false, replacesState = false, children }: Props = $props();

  function reveal(event: MouseEvent): void {
    const opensElsewhere = event.ctrlKey || event.metaKey || event.shiftKey;
    if (!screen.isPhone && !opensElsewhere) panelLayout.change(layout => revealPanel(layout, "artefacts"));
  }
</script>

<!-- eslint-disable svelte/no-navigation-without-resolve -- artefactAddress resolves it -->
<a
  href={artefactAddress(artefact, position)}
  aria-current={isCurrent ? "true" : undefined}
  data-sveltekit-keepfocus
  data-sveltekit-noscroll
  data-sveltekit-replacestate={replacesState ? "" : "off"}
  onclick={reveal}>{@render children()}</a
>

<!-- eslint-enable svelte/no-navigation-without-resolve -->

<style>
  a {
    min-width: 0;
    display: block;
    border-radius: var(--radius-medium);
    text-decoration: none;
  }
</style>
