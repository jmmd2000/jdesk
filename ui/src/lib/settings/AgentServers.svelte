<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { ConnectionLostError } from "$lib/data/rpcSocket";
  import { helper } from "$lib/helper.svelte";
  import ServerMark from "$lib/mcp/ServerMark.svelte";
  import type { AgentSetup } from "$lib/messages/replies";
  import ServerImageField from "./ServerImageField.svelte";

  /** `listed` has the names on jdesk's own list, where they have their image already. */
  let { listed }: { listed: string[] } = $props();

  let setups = $state.raw<AgentSetup[]>([]);
  let problem = $state<string | null>(null);
  let openName = $state<string | null>(null);

  const servers = $derived.by(() => {
    const own = setups.flatMap(({ agent, servers }) => servers.filter(server => server.from === "agent").map(server => ({ name: server.name, agent: agentNames[agent] })));
    const names = [...new Set(own.map(server => server.name))].filter(name => !listed.includes(name)).sort((first, second) => first.localeCompare(second));
    return names.map(name => ({ name, agents: own.filter(server => server.name === name).map(server => server.agent) }));
  });

  async function load(): Promise<void> {
    try {
      setups = await helper.actions.readSetup();
      problem = null;
    } catch (error) {
      // The next connection reads them again.
      if (!(error instanceof ConnectionLostError)) problem = `The agents' own servers didn't load. ${describeProblem(error)}.`;
    }
  }

  $effect(() => {
    if (helper.readyConnection > 0) void load();
  });
</script>

{#if problem}<p role="alert">{problem}</p>{/if}
{#if servers.length > 0}
  <section aria-label="Agents' own servers">
    <h3>Agents' own servers</h3>
    <ul>
      {#each servers as { name, agents } (name)}
        <li>
          <div class="server">
            <ServerMark server={name} size={28} />
            <div class="what"><b>{name}</b><span>{agents.join(", ")}</span></div>
            <Button variant="quiet" aria-label="Image of {name}" aria-expanded={openName === name} onclick={() => (openName = openName === name ? null : name)}>Image</Button>
          </div>
          {#if openName === name}<div class="image"><ServerImageField server={name} /></div>{/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  section {
    margin-top: 16px;
  }

  h3 {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .server {
    padding: 8px 0;
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .what {
    flex: 1;
    min-width: 0;
    display: grid;
    font-size: 13.5px;

    @media (width < 720px) {
      font-size: 15px;
    }
  }

  b {
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  span {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .image {
    margin: 0 0 12px;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background-subtle);
    display: grid;
    gap: 12px;
  }

  p {
    font-size: 13px;
    font-weight: 500;
  }
</style>
