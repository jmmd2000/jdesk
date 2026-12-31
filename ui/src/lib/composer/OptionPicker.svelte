<script lang="ts">
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import type { Option } from "$lib/messages/rows";

  interface Props {
    /** What is picked, such as "Mode". */
    label: string;
    options: (Option & { note?: string })[];
    chosen: string | null;
    /** Follows the name on the button, for a name that says too little by itself. A phone has no room for it. */
    suffix?: string;
    choose: (value: string) => void;
    /** Where the menu opens. */
    side?: "above" | "below";
    isAtEnd?: boolean;
  }

  /** Picks an effort level or a permission mode. An agent that offers none gets no picker. */
  let { label, options, chosen, suffix = "", choose, side = "above", isAtEnd }: Props = $props();

  const name = $derived(options.find(option => option.value === chosen)?.name ?? chosen);
  const items = $derived(options.map((option): MenuItem => ({ type: "choice", label: option.name, note: option.note, isChosen: option.value === chosen, choose: () => choose(option.value) })));
</script>

{#if options.length > 0}
  <Picker label="{label}: {name ?? 'none'}" menuLabel={label} {items} {side} {isAtEnd} size="medium"
    >{name ?? label}{#if name !== null && suffix}<span>{suffix}</span>{/if}</Picker
  >
{/if}

<style>
  span {
    margin-left: -2px;

    @container (width < 460px) {
      display: none;
    }

    @media (width < 720px) {
      display: none;
    }
  }
</style>
