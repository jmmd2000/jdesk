<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { agentNames } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { AgentSetup } from "$lib/messages/replies";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { findDifferences, serverNames, skillNames, type Difference } from "./differences";
  import SetUpTable, { type SetUpCell } from "./SetUpTable.svelte";

  /** What each agent works with, side by side. It only reads. */
  let setups = $state.raw<AgentSetup[] | null>(null);
  let problem = $state<string | null>(null);

  const agents = $derived(setups?.map(setup => setup.agent) ?? []);
  const differences = $derived(findDifferences(setups ?? []));
  const handsOverToken = $derived(setups?.some(setup => setup.servers.some(server => server.from === "jdesk" && server.has_token)) ?? false);

  const names = new Intl.ListFormat("en-IE");
  const kinds: Record<Difference["kind"], string | null> = { instructions: null, guard: null, skill: "Skill", server: "MCP server" };
  const problems: Record<Difference["problem"], string> = { missing: "Missing in", differs: "Different in" };

  $effect(() => {
    if (helper.readyConnection > 0) void load();
  });

  async function load(): Promise<void> {
    problem = null;
    try {
      setups = await helper.actions.readSetup();
    } catch (error) {
      problem = `${describeProblem(error)}.`;
    }
  }

  function instructionsCell({ instructions: { path, state } }: AgentSetup): SetUpCell {
    if (state === "missing") return { isMissing: true, detail: path };
    return { isMissing: false, text: path, detail: state === "differs" ? "Different text" : undefined };
  }

  function serverCell({ servers }: AgentSetup, name: string): SetUpCell {
    const server = servers.find(candidate => candidate.name === name);
    if (!server) return { isMissing: true };
    if (server.from === "agent") return { isMissing: false, text: "Own config" };
    return { isMissing: false, text: "From jdesk", detail: server.has_token ? "With a token" : undefined };
  }
</script>

<TopBar title="Set-up" />
<EmptyMain>
  {#if problem}
    <div class="board">
      <Notice title="The set-up didn't load">
        {problem}
        {#snippet footer()}<Button onclick={load}>Retry</Button>{/snippet}
      </Notice>
    </div>
  {:else if setups}
    <div class="board">
      <section aria-labelledby="differences">
        <h2 id="differences">
          Differences {#if differences.length > 0}<span class="count">{differences.length}</span>{/if}
        </h2>
        {#if differences.length > 0}
          <ul>
            {#each differences as { kind, name, problem: found, agents: lacking } (`${kind} ${name} ${found}`)}
              <li>
                <span class="what"
                  ><b>{showUnseen(name)}</b>
                  {#if kinds[kind]}<small>{kinds[kind]}</small>{/if}</span
                >
                <span>{problems[found]} {names.format(lacking.map(agent => agentNames[agent]))}</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p>None</p>
        {/if}
      </section>
      <SetUpTable
        label="General"
        {agents}
        rows={[
          { name: "Instructions", cells: setups.map(instructionsCell) },
          { name: "Push guard", cells: setups.map(setup => ({ isMissing: !setup.has_push_guard })) },
        ]}
      />
      <SetUpTable label="Skills" {agents} rows={skillNames(setups).map(name => ({ name, cells: (setups ?? []).map(setup => ({ isMissing: !setup.skills.includes(name) })) }))} />
      <div>
        <SetUpTable label="MCP servers" {agents} rows={serverNames(setups).map(name => ({ name, cells: (setups ?? []).map(setup => serverCell(setup, name)) }))} />
        {#if handsOverToken}<p class="note">An agent may keep a token from jdesk in its own files.</p>{/if}
      </div>
    </div>
  {/if}
</EmptyMain>

<style>
  .board {
    padding: 24px;
    /* The clouds show under the board and not behind its text. */
    background: var(--background);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;

    @media (width < 720px) {
      padding: 16px;
      gap: 16px;
    }
  }

  h2 {
    height: 20px;
    margin-bottom: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  .count {
    font-size: 12px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  ul {
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    font-size: 13px;
  }

  li {
    padding: 9px 14px;
    display: grid;
    grid-template-columns: 31% minmax(0, 1fr);
    color: var(--text-secondary);

    & + li {
      border-top: 1px solid var(--border);
    }

    @media (width < 720px) {
      padding-inline: 12px;
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .what {
    padding-right: 16px;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: 8px;
    overflow-wrap: anywhere;
  }

  b {
    min-width: 0;
    font-weight: 500;
    color: var(--text);
  }

  small {
    font-size: 12px;
    color: var(--text-tertiary);
  }

  p {
    font-size: 13px;
    color: var(--text-tertiary);
  }

  .note {
    margin-top: 10px;
    padding: 0 14px;
  }
</style>
