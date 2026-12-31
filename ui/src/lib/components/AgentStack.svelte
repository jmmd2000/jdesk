<script lang="ts">
  import type { Agent } from "$lib/messages/rows";
  import AgentMark from "./AgentMark.svelte";

  /**
   * The marks of the agents that a chat used, the current one first. Up to two others stand smaller behind its left side. They take no
   * room, so the current marks of a list stay in line. A row needs 8 pixels in front of its first mark for them.
   */
  let { agents }: { agents: Agent[] } = $props();

  const others = $derived(agents.slice(1, 3));
</script>

<span class="stack">
  {#each agents.slice(0, 1) as current (current)}<AgentMark agent={current} />{/each}
  {#each others as agent, index (agent)}
    <span class="behind" style:--top={others.length === 1 ? "2px" : index === 0 ? "-3px" : "7px"}><AgentMark {agent} /></span>
  {/each}
</span>

<style>
  .stack {
    flex: none;
    position: relative;
    width: 14px;
    height: 14px;
    display: block;
  }

  /* The mark in front is cut out of the one behind it, because the colour of the row under them changes. */
  .behind {
    position: absolute;
    top: var(--top);
    left: -8px;
    mask-image: radial-gradient(circle at 15px calc(7px - var(--top)), transparent 7.5px, black 8px);

    & > :global(*) {
      width: 10px;
      height: 10px;
    }
  }
</style>
