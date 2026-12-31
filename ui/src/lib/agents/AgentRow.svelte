<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Button from "$lib/components/Button.svelte";
  import { agentList } from "$lib/composer/agentList.svelte";
  import type { AgentChoice } from "$lib/messages/replies";
  import { commandFor, describeAgentProblem } from "./problems";

  /** An agent with its state, and what to run when it can't be used yet. `report` gets what went wrong with a check, or null. */
  let { choice, report }: { choice: AgentChoice; report: (problem: string | null) => void } = $props();

  const isReady = $derived(choice.is_available && choice.is_signed_in === true);
  const command = $derived(choice.problem ? commandFor(choice.problem) : choice.is_signed_in === false ? choice.sign_in_command : null);

  function describeState({ problem, is_signed_in: isSignedIn, plan }: AgentChoice): string {
    if (problem) return describeAgentProblem(problem);
    if (isSignedIn === null) return "Sign-in not checked";
    return isSignedIn ? (plan ?? "Signed in") : "Not signed in";
  }

  async function check(): Promise<void> {
    report(null);
    report(await agentList.check(choice.agent));
  }
</script>

<li>
  <AgentMark agent={choice.agent} />
  <b>{agentNames[choice.agent]}</b>
  {#if choice.version}<small>{choice.version}</small>{/if}
  <span class="state">{describeState(choice)}</span>
  {#if choice.tested_version}<small class="tested">Tested with {choice.tested_version}</small>{/if}
  {#if !isReady}
    <div class="help">
      {#if command}<code>{command}</code>{/if}
      <Button disabled={agentList.checking !== null} onclick={check}>{agentList.checking === choice.agent ? "Checking" : "Check"}</Button>
    </div>
  {/if}
</li>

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
    color: var(--text);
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

  .tested {
    width: 100%;
    padding-left: 22px;
  }

  .help {
    width: 100%;
    padding: 6px 0 0 22px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  code {
    min-width: 0;
    font: 400 calc(12px * var(--text-scale))/1.6 var(--mono);
    letter-spacing: 0;
    overflow-wrap: anywhere;
    user-select: all;
  }

  /* With no command the button stays at the end. */
  .help > :global(button) {
    flex: none;
    margin-left: auto;
  }
</style>
