<script lang="ts">
  import type { Snippet } from "svelte";
  import { agentNames } from "$lib/chats/labels";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import ServerMark from "$lib/mcp/ServerMark.svelte";
  import type { Agent } from "$lib/messages/rows";

  interface Props {
    name: string;
    /** The agents that have the server in their own config. */
    agents: Agent[];
    /** The address or the command. Only a server of jdesk's own list has one here. */
    connection?: string;
    notes: string[];
    /** Null for a server that can't be switched on for every agent. */
    isOn: boolean | null;
    toggle: () => void;
    button?: Snippet;
  }

  let { name, agents, connection, notes, isOn, toggle, button }: Props = $props();
</script>

<div class={["server", { isOff: connection !== undefined && isOn === false }]}>
  <ServerMark server={name} size={28} />
  <div class="what">
    <b>{name}</b>
    {#if connection}<span class="connection">{connection}</span>{/if}
    {#if agents.length > 0}
      <!-- The name beside each mark says the same as the mark. -->
      <span class="agents">
        {#each agents as agent (agent)}<span class="agent"><i aria-hidden="true"><AgentMark {agent} /></i>{agentNames[agent]}</span>{/each}
      </span>
    {/if}
    {#each notes as note (note)}<small>{note}</small>{/each}
  </div>
  {@render button?.()}
  <div class="switch">
    {#if isOn !== null}<Switch label="Use {name} in every agent" {isOn} {toggle} />{/if}
  </div>
</div>

<style>
  .server {
    padding: 8px 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .what {
    flex: 1;
    min-width: 0;
    margin-left: 4px;
    display: grid;
    font-size: calc(13.5px * var(--text-scale));

    @media (width < 720px) {
      font-size: calc(15px * var(--text-scale));
    }
  }

  b {
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  .isOff b {
    color: var(--text-secondary);
  }

  .connection {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 400 calc(12px * var(--text-scale))/1.6 var(--mono);
    letter-spacing: 0;
    color: var(--text-secondary);
  }

  .agents {
    display: flex;
    flex-wrap: wrap;
    gap: 0 12px;
    font-size: calc(12px * var(--text-scale));
    line-height: 1.6;
    color: var(--text-secondary);
  }

  .agent {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  i {
    display: flex;
  }

  small {
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);
  }

  /* A row with no switch keeps its place, so that the buttons stay in one line. */
  .switch {
    flex: none;
    width: 32px;
    display: flex;
  }
</style>
