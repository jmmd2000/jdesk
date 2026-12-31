<script lang="ts">
  import type { Component } from "svelte";
  import ArtefactsPanel from "$lib/artefacts/ArtefactsPanel.svelte";
  import ChangesPanel from "$lib/changes/ChangesPanel.svelte";
  import McpPanel from "$lib/mcp/McpPanel.svelte";
  import SummaryPanel from "$lib/summaries/SummaryPanel.svelte";
  import SubagentsPanel from "$lib/subagents/SubagentsPanel.svelte";
  import UsagePanel from "$lib/usage/UsagePanel.svelte";
  import ChatsPanel from "./ChatsPanel.svelte";
  import type { PanelID } from "./layout";

  /** Draws a panel by its name. */
  let { panel }: { panel: PanelID } = $props();

  const components: Record<PanelID, Component> = {
    ...{ chats: ChatsPanel, usage: UsagePanel, subagents: SubagentsPanel },
    ...{ changes: ChangesPanel, artefacts: ArtefactsPanel, summary: SummaryPanel, mcp: McpPanel },
  };
  const View = $derived(components[panel]);
</script>

<View />
