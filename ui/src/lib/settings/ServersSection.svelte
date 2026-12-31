<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { ConnectionLostError } from "$lib/data/rpcSocket";
  import { helper } from "$lib/helper.svelte";
  import type { FoundServer, McpServer } from "$lib/messages/replies";
  import { describeConnection, hasSecret, newDraft, toDraft } from "./serverDraft";
  import ServerForm from "./ServerForm.svelte";
  import ServerImageField from "./ServerImageField.svelte";
  import ServerListRow from "./ServerListRow.svelte";
  import { joinServers, obstacleLabels } from "./serverRows";
  import SettingsSection from "./SettingsSection.svelte";

  const tokenNote = "Antigravity keeps its token as plain text";

  /** jdesk's own list. */
  let { servers }: { servers: McpServer[] } = $props();

  /** The servers in the agents' own configs. */
  let found = $state.raw<FoundServer[]>([]);
  let isLoaded = $state(!helper.offers("sharedServers"));
  /** The row whose form or image is open. A new server has a key that no row has. */
  let openKey = $state<string | null>(null);
  let problem = $state<string | null>(null);
  let loadProblem = $state<string | null>(null);

  const rows = $derived(joinServers(servers, found));
  const isAdding = $derived(openKey !== null && !rows.some(row => row.key === openKey));

  async function loadFound(): Promise<void> {
    try {
      found = await helper.actions.findServers();
      loadProblem = null;
      isLoaded = true;
    } catch (error) {
      // The next connection reads them again.
      if (!(error instanceof ConnectionLostError)) loadProblem = `The agents' servers didn't load. ${describeProblem(error)}.`;
    }
  }

  $effect(() => {
    if (helper.settingsVersion > 0 && helper.offers("sharedServers")) void loadFound();
  });

  async function change(action: () => Promise<void>): Promise<void> {
    problem = null;
    try {
      await action();
    } catch (error) {
      problem = `Not saved. ${describeProblem(error)}.`;
    }
  }

  function notesOf(server: FoundServer): string[] {
    const obstacle = obstacleLabels[server.sharing];
    if (obstacle) return [obstacle];
    const reachesAntigravity = server.sharing !== "not_needed" && !server.agents.includes("antigravity");
    return server.has_token && reachesAntigravity ? [tokenNote] : [];
  }

  function isOn({ sharing }: FoundServer): boolean | null {
    return sharing === "on" || sharing === "off" ? sharing === "on" : null;
  }
</script>

<SettingsSection title="MCP servers" note="From the next start of a chat">
  {#snippet action()}<Button onclick={() => (openKey = crypto.randomUUID())}><Icon name="plus" />Add server</Button>{/snippet}
  {#if isAdding && openKey}
    {#key openKey}<ServerForm start={newDraft(openKey)} isNew close={() => (openKey = null)} />{/key}
  {/if}
  {#if rows.length > 0}
    <p class="column" aria-hidden="true">Use in every agent</p>
    <ul>
      {#each rows as row (row.key)}
        <li>
          {#if row.kind === "own"}
            {@const server = row.server}
            {#if row.key === openKey}
              <ServerForm start={toDraft(server)} isNew={false} close={() => (openKey = null)} />
            {:else}
              <ServerListRow
                name={row.name}
                agents={row.agents}
                connection={describeConnection(server)}
                notes={hasSecret(server) && !row.agents.includes("antigravity") ? [tokenNote] : []}
                isOn={server.is_on}
                toggle={() => change(() => helper.actions.saveServer({ ...server, is_on: !server.is_on }))}
              >
                {#snippet button()}<Button variant="quiet" aria-label="Edit {row.name}" onclick={() => (openKey = row.key)}>Edit</Button>{/snippet}
              </ServerListRow>
            {/if}
          {:else}
            {@const server = row.server}
            <ServerListRow
              name={row.name}
              agents={row.agents}
              notes={notesOf(server)}
              isOn={isOn(server)}
              toggle={() => change(() => helper.actions.shareServer(server.name, server.agents[0], server.sharing !== "on"))}
            >
              {#snippet button()}
                {#if helper.offers("serverImages")}
                  <Button variant="quiet" aria-label="Image of {row.name}" aria-expanded={openKey === row.key} onclick={() => (openKey = openKey === row.key ? null : row.key)}>Image</Button>
                {/if}
              {/snippet}
            </ServerListRow>
            {#if row.key === openKey}<div class="image"><ServerImageField server={row.name} /></div>{/if}
          {/if}
        </li>
      {/each}
    </ul>
  {:else if !isAdding && isLoaded}
    <p>None</p>
  {/if}
  {#each [problem, loadProblem].filter(text => text !== null) as text (text)}<p role="alert">{text}</p>{/each}
</SettingsSection>

<style>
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
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);

    &[role="alert"] {
      font-weight: 500;
      color: var(--text);
    }
  }

  .column {
    text-align: right;
    font-size: calc(12px * var(--text-scale));
  }
</style>
