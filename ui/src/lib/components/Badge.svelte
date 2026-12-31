<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Agent } from "$lib/messages/rows";

  /** `needsAnswer` adds a dot, for something that waits for the person using the app. It has the colour of the agent that asks. */
  let { needsAnswer = false, agent = null, children }: { needsAnswer?: boolean; agent?: Agent | null; children: Snippet } = $props();
</script>

<span class={["badge", { needsAnswer }]} style:--agent-colour={agent ? `var(--agent-${agent})` : null}>
  {#if needsAnswer}<i></i>{/if}{@render children()}
</span>

<style>
  .badge {
    height: 20px;
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius-tiny);
    background: var(--background);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
    white-space: nowrap;

    &.needsAnswer {
      color: var(--text);
    }

    @media (width < 720px) {
      height: 24px;
      font-size: calc(13px * var(--text-scale));
    }
  }

  i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--agent-colour, var(--accent));
  }
</style>
