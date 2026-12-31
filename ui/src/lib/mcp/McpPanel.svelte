<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { agentNames } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatServer } from "$lib/messages/replies";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import { chatServers } from "./chatServers.svelte";

  const chat = $derived(openChat.row);

  const servers = $derived(chat && chatServers.of(chat.id));
  const problem = $derived(chat && chatServers.problemOf(chat.id));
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
</script>

<Panel panel="mcp" note={servers && servers.length > 0 ? servers.length : undefined}>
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
