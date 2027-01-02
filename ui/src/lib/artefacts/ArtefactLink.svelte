<script lang="ts">
  import type { HTMLAnchorAttributes } from "svelte/elements";
  import type { ArtefactRow } from "$lib/messages/rows";
  import { artefactAddress } from "./artefactAddress";
  import { artefactMotion } from "./artefactMotion.svelte";

  interface Props extends HTMLAnchorAttributes {
    artefact: ArtefactRow;
    /** Left out, the link follows the newest version. */
    position?: number;
    isCurrent?: boolean;
    /** The key of the small picture in the link, which the artefact grows from. */
    picture?: string;
  }

  /** Opens an artefact beside its chat. */
  let { artefact, position, isCurrent = false, picture, href, onclick, children, ...attributes }: Props = $props();
</script>

<!-- eslint-disable svelte/no-navigation-without-resolve -- artefactAddress resolves it -->
<a
  {...attributes}
  href={href ?? artefactAddress(artefact, position)}
  aria-current={isCurrent ? "true" : undefined}
  data-sveltekit-keepfocus
  data-sveltekit-noscroll
  onclick={event => {
    artefactMotion.startFrom(picture);
    onclick?.(event);
  }}>{@render children?.()}</a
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
