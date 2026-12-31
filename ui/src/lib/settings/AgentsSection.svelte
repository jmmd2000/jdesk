<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Button from "$lib/components/Button.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import { agentList } from "$lib/composer/agentList.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { AgentChoice } from "$lib/messages/replies";
  import type { Agent } from "$lib/messages/rows";
  import { helperSettings } from "./savedSettings.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { hasSubagents }: { hasSubagents: boolean } = $props();

  let checking = $state<Agent | null>(null);
  let problem = $state<string | null>(null);

  function describeState({ is_available: isAvailable, is_signed_in: isSignedIn, plan }: AgentChoice): string {
    if (!isAvailable) return "Not installed";
    if (isSignedIn === null) return "Sign-in not checked";
    return isSignedIn ? (plan ?? "Signed in") : "Not signed in";
  }

  async function check(agent: Agent): Promise<void> {
    checking = agent;
    problem = null;
    try {
      await helper.actions.checkAgent(agent);
      problem = await agentList.load();
    } catch (error) {
      problem = `${agentNames[agent]} was not checked. ${describeProblem(error).replace(/\.$/, "")}.`;
    } finally {
      checking = null;
    }
  }
</script>

<SettingsSection title="Agents">
  <ul>
    {#each agentList.agents as choice (choice.agent)}
      {@const isReady = !choice.is_available || choice.is_signed_in === true}
      <li>
        <AgentMark agent={choice.agent} />
        <b>{agentNames[choice.agent]}</b>
        {#if choice.version}<small>{choice.version}</small>{/if}
        <span class="state">{describeState(choice)}</span>
        {#if !isReady}
          <div class="help">
            {#if choice.is_signed_in === false}<code>{choice.sign_in_command}</code>{/if}
            <Button disabled={checking !== null} onclick={() => check(choice.agent)}>{checking === choice.agent ? "Checking" : "Check"}</Button>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  <SettingRow label="Subagents in other agents">
    <Switch label="Subagents in other agents" isOn={hasSubagents} toggle={() => void helperSettings.change({ subagents_in_other_agents: !hasSubagents })} />
  </SettingRow>
  {#if problem}<p role="alert">{problem}</p>{/if}
</SettingsSection>

<style>
  li {
    padding: 10px 0;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 8px;
    font-size: calc(13.5px * var(--text-scale));

    @media (width < 720px) {
      padding: 12px 0;
      font-size: calc(15px * var(--text-scale));
    }
  }

  b {
    font-weight: 500;
  }

  small {
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .state {
    margin-left: auto;
    color: var(--text-secondary);
  }

  .help {
    width: 100%;
    padding: 6px 0 0 24px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  code {
    font: 400 calc(12px * var(--text-scale))/1.6 var(--mono);
    letter-spacing: 0;
    user-select: all;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }
</style>
