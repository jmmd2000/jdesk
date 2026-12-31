<script lang="ts">
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import type { Mode } from "$lib/messages/rows";

  let { modes, chosen, choose }: { modes: Mode[]; chosen: string | null; choose: (mode: string) => void } = $props();

  const name = $derived(modes.find(mode => mode.value === chosen)?.name ?? chosen ?? "Mode");
  const items = $derived(modes.map((mode): MenuItem => ({ type: "choice", label: mode.name, isChosen: mode.value === chosen, choose: () => choose(mode.value) })));
</script>

{#if modes.length > 0}<Picker label="Mode: {name}" menuLabel="Mode" {items} side="above" size="medium">{name}</Picker>{/if}
