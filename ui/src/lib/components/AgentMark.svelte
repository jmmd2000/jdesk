<script lang="ts">
  // The content policy blocks images that are written into the code, so a logo stays a file.
  import claudeLogo from "$lib/assets/agents/claude.svg?no-inline";
  import geminiLogo from "$lib/assets/agents/gemini.svg?no-inline";
  import gptLogo from "$lib/assets/agents/gpt.svg?no-inline";
  import { agentNames } from "$lib/chats/labels";
  import type { Agent } from "$lib/messages/rows";

  /** The logo of the models that the agent runs. A plain one has no colour of its own, so it takes the text's. */
  const logos: Record<Agent, { file: string; isPlain: boolean }> = {
    claude: { file: claudeLogo, isPlain: false },
    codex: { file: gptLogo, isPlain: true },
    antigravity: { file: geminiLogo, isPlain: false },
  };

  let { agent }: { agent: Agent } = $props();

  const name = $derived(agentNames[agent]);
  const logo = $derived(logos[agent]);
</script>

{#if logo.isPlain}
  <span role="img" aria-label={name} title={name} style:mask-image="url({logo.file})"></span>
{:else}
  <img src={logo.file} alt={name} title={name} />
{/if}

<style>
  img,
  span {
    flex: none;
    width: 14px;
    height: 14px;
    display: block;
  }

  span {
    background: currentColor;
    mask-size: contain;
  }
</style>
