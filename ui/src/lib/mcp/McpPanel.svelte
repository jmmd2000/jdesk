<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { agentNames } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { ConnectionLostError } from "$lib/data/rpcSocket";
  import { helper } from "$lib/helper.svelte";
  import type { ChatServer } from "$lib/messages/replies";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import { panelLayout } from "$lib/shell/panelLayout.svelte";

  const chat = $derived(openChat.row);
  const chatID = $derived(chat?.id);

  let loaded = $state.raw<{ chatID: string; servers: ChatServer[] } | null>(null);
  let problem = $state.raw<{ chatID: string; text: string } | null>(null);

  const servers = $derived(loaded && loaded.chatID === chatID ? loaded.servers : null);
  const groups = $derived.by(() => {
    if (!servers) return [];
    const from = (origin: ChatServer["origin"]) => servers.filter(server => server.origin === origin);
    return [
      { title: chat?.agent ? `${agentNames[chat.agent]}'s config` : "Agent's config", servers: from("agent") },
      { title: "jdesk's list", servers: from("jdesk") },
      { title: "Other", servers: from(null) },
    ].filter(group => group.servers.length > 0);
  });

  const stateLabels = { failed: "Didn't start", needs_sign_in: "Needs sign-in" } as const;

  /** Changes when the chat starts or ends a turn, and with each call it makes. */
  const activity = $derived(chat && `${chat.state} ${helper.rows.chatRows(chat.id).toolCalls.length}`);

  $effect(() => {
    void activity;
    if (chatID !== undefined && helper.readyConnection > 0 && !panelLayout.isFolded("mcp")) void load(chatID);
  });

  async function load(id: string): Promise<void> {
    try {
      loaded = { chatID: id, servers: await helper.actions.readChatServers(id) };
      problem = null;
    } catch (error) {
      // The next connection reads them again.
      if (!(error instanceof ConnectionLostError)) problem = { chatID: id, text: `The servers didn't load. ${describeProblem(error)}.` };
    }
  }
</script>

<Panel panel="mcp" note={servers && servers.length > 0 ? servers.length : undefined}>
  {#snippet controls()}
    {#if helper.offers("settings")}<span class="toList"><Button isSmall onclick={() => goto(resolve("/settings"))}>Settings</Button></span>{/if}
  {/snippet}

  <div class="content">
    {#if problem && problem.chatID === chatID}<p role="alert">{problem.text}</p>{/if}
    {#if !chat}
      <p>No open chat</p>
    {:else if servers}
      {#each groups as group (group.title)}
        <section aria-label={group.title}>
          <h3>{group.title}</h3>
          <ul>
            {#each group.servers as server (server.name)}
              <li>
                <div class="server">
                  <b>{server.name}</b>
                  {#if server.state}<span class="state">{stateLabels[server.state]}</span>{/if}
                </div>
                {#if server.tools.length > 0}
                  <dl>
                    {#each server.tools as tool (tool.name)}
                      <div>
                        <dt title={tool.name}>{tool.name}</dt>
                        <dd>{tool.calls} {tool.calls === 1 ? "call" : "calls"}</dd>
                      </div>
                    {/each}
                  </dl>
                {/if}
              </li>
            {/each}
          </ul>
        </section>
      {:else}
        <p>None known</p>
      {/each}
    {/if}
  </div>
</Panel>

<style>
  .toList {
    margin-left: auto;
    padding-right: 4px;
  }

  .content {
    padding: 4px 8px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }

  h3 {
    font-size: 12px;
    font-weight: 400;
    line-height: 20px;
    color: var(--text-tertiary);
  }

  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }

  .server,
  dl > div {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }

  .server {
    font-size: 13px;
    line-height: 22px;
  }

  b {
    min-width: 0;
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  .state {
    flex: none;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  dl {
    margin: 0;
    font-size: 12px;
    line-height: 20px;
    color: var(--text-secondary);
  }

  dt {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--mono);
    letter-spacing: 0;
  }

  dd {
    flex: none;
    margin: 0;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  p {
    font-size: 13px;
    color: var(--text-tertiary);
  }
</style>
