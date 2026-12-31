<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatServer } from "$lib/messages/replies";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import { chatServers } from "./chatServers.svelte";
  import { turnBars } from "./turnBars";
  import UnusedServers from "./UnusedServers.svelte";
  import UsedServer from "./UsedServer.svelte";

  /** One call in a turn is a low bar, also when no turn has more. */
  const fewestForFullHeight = 7;

  const chat = $derived(openChat.row);
  const loaded = $derived(chat && chatServers.of(chat.id));
  const problem = $derived(chat && chatServers.problemOf(chat.id));

  const callsOf = (server: ChatServer) => server.tools.reduce((sum, tool) => sum + tool.calls, 0);

  const used = $derived.by(() => {
    if (!loaded) return [];
    const { servers, turns } = loaded;
    return servers
      .map(server => ({ server, calls: callsOf(server), bars: turnBars(turns, server.turns) }))
      .filter(({ calls }) => calls > 0)
      .sort((one, other) => other.calls - one.calls);
  });
  /** The servers share it, so their bars can be compared. */
  const mostCalls = $derived(Math.max(fewestForFullHeight, ...used.flatMap(({ bars }) => bars.map(bar => bar.calls))));

  const unused = $derived(loaded?.servers.filter(server => callsOf(server) === 0) ?? []);
  const isReady = $derived(used.length === 0 && unused.some(server => server.state === null));
</script>

<Panel panel="mcp" note={loaded && loaded.servers.length > 0 ? loaded.servers.length : undefined}>
  {#snippet controls()}
    {#if helper.offers("settings")}<span class="toList"><Button isSmall onclick={() => goto(resolve("/settings"))}>Settings</Button></span>{/if}
  {/snippet}

  <div class="content">
    {#if chat && problem}
      <p role="alert">{problem}</p>
      <div><Button onclick={() => chatServers.load(chat.id)}>Retry</Button></div>
    {/if}
    {#if !chat}
      <p>No open chat</p>
    {:else if loaded}
      {#if used.length > 0}
        <ul>
          {#each used as { server, calls, bars } (server.name)}
            <li><UsedServer {server} {calls} {bars} {mostCalls} /></li>
          {/each}
        </ul>
      {/if}
      {#if unused.length > 0}
        <UnusedServers title={isReady ? "Ready" : "Not used"} servers={unused} />
      {/if}
      {#if loaded.servers.length === 0}<p>None known</p>{/if}
    {/if}
  </div>
</Panel>

<style>
  .toList {
    margin-left: auto;
    padding-right: 4px;
  }

  .content,
  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
  }

  .content {
    padding: 8px 8px 4px;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);
  }
</style>
