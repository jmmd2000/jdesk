<script lang="ts">
  import type { ChatServer } from "$lib/messages/replies";
  import ServerMark from "./ServerMark.svelte";
  import { stateLabels } from "./stateLabels";

  let { title, servers }: { title: string; servers: ChatServer[] } = $props();

  /** The ones that need the user come last, on lines of their own. */
  const lists = $derived([servers.filter(server => server.state === null), servers.filter(server => server.state !== null)].filter(list => list.length > 0));
</script>

<section aria-label={title}>
  <h3>{title}</h3>
  {#each lists as list (list[0].name)}
    <ul>
      {#each list as server (server.name)}
        <li>
          <ServerMark server={server.name} size={20} isGrey />
          <span>{server.name}</span>
          {#if server.state}<b>{stateLabels[server.state]}</b>{/if}
        </li>
      {/each}
    </ul>
  {/each}
</section>

<style>
  section {
    display: grid;
    gap: 10px;
  }

  h3 {
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    color: var(--text-tertiary);
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
  }

  li {
    max-width: 100%;
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  b {
    flex: none;
    font-weight: 500;
    color: var(--warning);
  }
</style>
