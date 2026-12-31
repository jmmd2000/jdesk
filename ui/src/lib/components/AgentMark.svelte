<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import type { Agent } from "$lib/messages/rows";

  let { agent }: { agent: Agent } = $props();
</script>

<abbr title={agentNames[agent]}>{agentNames[agent][0]}</abbr>

<style>
  abbr {
    flex: none;
    width: 10px;
    font-size: 11px;
    font-weight: 600;
    line-height: 1;
    letter-spacing: 0;
    text-align: center;
    text-decoration: none;
  }
</style>
