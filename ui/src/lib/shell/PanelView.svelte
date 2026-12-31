<script lang="ts">
  import type { Component } from "svelte";
  import ArtefactsPanel from "$lib/artefacts/ArtefactsPanel.svelte";
  import ChangesPanel from "$lib/changes/ChangesPanel.svelte";
  import UsagePanel from "$lib/usage/UsagePanel.svelte";
  import ChatsPanel from "./ChatsPanel.svelte";
  import type { PanelID } from "./layout";

  /** Draws a panel by its name. */
  let { panel }: { panel: PanelID } = $props();

  const components: Record<PanelID, Component> = { chats: ChatsPanel, usage: UsagePanel, changes: ChangesPanel, artefacts: ArtefactsPanel };
  const View = $derived(components[panel]);
</script>

<View />
