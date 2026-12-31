<script lang="ts">
  // The content policy blocks images that are written into the code, so an icon stays a file.
  import claudeIcon from "$lib/assets/agents/claude.svg?no-inline";
  import { agentNames } from "$lib/chats/labels";
  import type { Agent } from "$lib/messages/rows";

  const icons: Partial<Record<Agent, string>> = { claude: claudeIcon };

  let { agent }: { agent: Agent } = $props();
</script>

{#if icons[agent]}
  <img src={icons[agent]} alt={agentNames[agent]} title={agentNames[agent]} />
{:else}
  <abbr title={agentNames[agent]}>{agentNames[agent][0]}</abbr>
{/if}

<style>
  img,
  abbr {
    flex: none;
    width: 14px;
  }

  img {
    height: 14px;
    display: block;
  }

  abbr {
    font-size: 11px;
    font-weight: 600;
    line-height: 1;
    letter-spacing: 0;
    text-align: center;
    text-decoration: none;
  }
</style>
