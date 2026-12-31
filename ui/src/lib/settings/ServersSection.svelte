<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import ServerMark from "$lib/mcp/ServerMark.svelte";
  import type { McpServer } from "$lib/messages/replies";
  import AgentServers from "./AgentServers.svelte";
  import { describeConnection, hasSecret, newDraft, toDraft } from "./serverDraft";
  import ServerForm from "./ServerForm.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { servers }: { servers: McpServer[] } = $props();

  /** The ID of the server whose form is open. A new one has an ID that is not in the list. */
  let openID = $state<string | null>(null);
  let problem = $state<string | null>(null);

  const isAdding = $derived(openID !== null && !servers.some(server => server.id === openID));

  async function toggle(server: McpServer): Promise<void> {
    problem = null;
    try {
      await helper.actions.saveServer({ ...server, is_on: !server.is_on });
    } catch (error) {
      problem = `Not saved. ${describeProblem(error)}.`;
    }
  }
</script>

<SettingsSection title="MCP servers" note="From the next start of a chat">
  {#snippet action()}<Button onclick={() => (openID = crypto.randomUUID())}><Icon name="plus" />Add server</Button>{/snippet}
  {#if isAdding && openID}
    {#key openID}<ServerForm start={newDraft(openID)} isNew close={() => (openID = null)} />{/key}
  {/if}
  {#if servers.length > 0}
    <ul>
      {#each servers as server (server.id)}
        <li>
          {#if server.id === openID}
            <ServerForm start={toDraft(server)} isNew={false} close={() => (openID = null)} />
          {:else}
            <div class={["server", { isOff: !server.is_on }]}>
              <ServerMark server={server.name} size={28} />
              <div class="what">
                <b>{server.name}</b>
                <span>{describeConnection(server)}</span>
                {#if hasSecret(server)}<small>Antigravity keeps its token as plain text</small>{/if}
              </div>
              <Button variant="quiet" aria-label="Edit {server.name}" onclick={() => (openID = server.id)}>Edit</Button>
              <Switch label={server.name} isOn={server.is_on} toggle={() => toggle(server)} />
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {:else if !isAdding}
    <p>None</p>
  {/if}
  {#if problem}<p role="alert">{problem}</p>{/if}
  {#if helper.offers("setUp") && helper.offers("serverImages")}<AgentServers listed={servers.map(server => server.name)} />{/if}
</SettingsSection>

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
    font-size: 13.5px;

    @media (width < 720px) {
      font-size: 15px;
    }
  }

  b {
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  .isOff b {
    color: var(--text-secondary);
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 400 12px/1.6 var(--mono);
    letter-spacing: 0;
    color: var(--text-secondary);
  }

  small {
    font-size: 12px;
    color: var(--text-tertiary);
  }

  p {
    font-size: 13px;
    color: var(--text-tertiary);

    &[role="alert"] {
      font-weight: 500;
      color: var(--text);
    }
  }
</style>
