<script lang="ts">
  import type { Component } from "svelte";
  import ArtefactsPanel from "$lib/artefacts/ArtefactsPanel.svelte";
  import ChangesPanel from "$lib/changes/ChangesPanel.svelte";
  import NotePanel from "$lib/notes/NotePanel.svelte";
  import SubagentsPanel from "$lib/subagents/SubagentsPanel.svelte";
  import UsagePanel from "$lib/usage/UsagePanel.svelte";
  import ChatsPanel from "./ChatsPanel.svelte";
  import type { PanelID } from "./layout";

  /** Draws a panel by its name. */
  let { panel }: { panel: PanelID } = $props();

  const components: Record<PanelID, Component> = {
    ...{ chats: ChatsPanel, usage: UsagePanel, subagents: SubagentsPanel },
    ...{ changes: ChangesPanel, artefacts: ArtefactsPanel, note: NotePanel },
  };
  const View = $derived(components[panel]);
</script>

<View />
