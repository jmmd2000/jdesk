<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import type { Agent } from "$lib/messages/rows";
  import { agentLogos } from "./agentLogos";

  let { agent }: { agent: Agent } = $props();

  const name = $derived(agentNames[agent]);
  const logo = $derived(agentLogos[agent]);
</script>

{#if logo.isPlain}
  <span role="img" aria-label={name} title={name} style:mask-image="url({logo.file})"></span>
{:else}
  <img src={logo.file} alt={name} title={name} />
{/if}

<style>
  img,
  span {
    flex: none;
    width: 14px;
    height: 14px;
    display: block;
  }

  span {
    background: currentColor;
    mask-size: contain;
  }
</style>
