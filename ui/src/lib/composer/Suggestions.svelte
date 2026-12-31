<script lang="ts">
  import { findTypedWord, replaceTypedWord, suggestCommands, suggestFiles } from "$lib/chats/suggestions";
  import Icon from "$lib/components/Icon.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { SlashCommand } from "$lib/messages/rows";

  interface Props {
    text: string;
    cursor: number;
    commands: SlashCommand[];
    /** Names the commands that are built into the agent. */
    agentName: string;
    /** The folder whose files are listed. */
    folder: string;
    listID: string;
    /** The ID of the suggestion that Enter picks, for the box to point at. */
    activeID: string | null;
    pick: (text: string, cursor: number) => void;
  }

  /** The commands or the files that fit the word at the cursor. The keys stay in the message box, which passes them on to `handleKey`. */
  let { text, cursor, commands, agentName, folder, listID, activeID = $bindable(), pick }: Props = $props();

  let files = $state.raw<string[]>([]);
  let isCut = $state(false);
  let problem = $state<string | null>(null);
  let activeIndex = $state(0);
  /** The text at which Escape closed the list. The next letter opens it again. */
  let dismissedText = $state<string | null>(null);

  const word = $derived(findTypedWord(text, cursor));
  const wordType = $derived(word?.type);
  const query = $derived(word?.query);
  const isFileList = $derived(wordType === "file" && folder !== "");
  const suggestions = $derived.by(() => {
    if (!word || dismissedText === text) return [];
    if (word.type === "command") return suggestCommands(commands, word.query, agentName);
    return isFileList ? suggestFiles(files, word.query) : [];
  });
  /** The whole list is in groups. Once something is typed the best match comes first, so each command names its own group. */
  const isGrouped = $derived(wordType === "command" && query === "");
  const startsGroup = (index: number) => isGrouped && suggestions[index].group !== suggestions[index - 1]?.group;
  const optionID = (index: number) => `${listID}-${index}`;

  $effect(() => {
    if (isFileList) void loadFiles(folder);
  });

  $effect(() => {
    void wordType;
    void query;
    activeIndex = 0;
  });

  $effect(() => {
    activeID = suggestions.length > 0 ? optionID(activeIndex) : null;
  });

  async function loadFiles(path: string): Promise<void> {
    problem = null;
    try {
      const reply = await helper.actions.listFiles(path);
      if (path !== folder) return;
      files = reply.files;
      isCut = reply.more;
    } catch (error) {
      files = [];
      problem = `The files didn't load. ${describeProblem(error)}.`;
    }
  }

  function pickAt(index: number): void {
    if (!word) return;
    const replaced = replaceTypedWord(text, word, suggestions[index].text);
    pick(replaced.text, replaced.cursor);
  }

  function move(step: 1 | -1): void {
    activeIndex = (activeIndex + step + suggestions.length) % suggestions.length;
    document.getElementById(optionID(activeIndex))?.scrollIntoView({ block: "nearest" });
  }

  /** Returns true when the key was for the list. A command that is typed in full is ready to send, so Enter is left to the box. */
  export function handleKey(event: KeyboardEvent): boolean {
    if (suggestions.length === 0 || event.isComposing || event.shiftKey) return false;
    const isTypedInFull = word?.type === "command" && suggestions[activeIndex].text === `/${word.query}`;
    if (event.key === "ArrowDown") move(1);
    else if (event.key === "ArrowUp") move(-1);
    else if (event.key === "Escape") dismissedText = text;
    else if (event.key === "Tab" || (event.key === "Enter" && !isTypedInFull)) pickAt(activeIndex);
    else return false;
    return true;
  }
</script>

{#if suggestions.length > 0}
  <div class="list">
    <ul id={listID} role="listbox" aria-label={wordType === "command" ? "Commands" : "Files"}>
      {#each suggestions as suggestion, index (index)}
        {#if startsGroup(index)}<li class="heading" role="presentation">{suggestion.group}</li>{/if}
        <!-- The focus stays in the message box, where the keys are read. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id={optionID(index)} role="option" aria-selected={index === activeIndex} onmousedown={event => event.preventDefault()} onclick={() => pickAt(index)}>
          {#if wordType === "file"}<Icon name="file" />{/if}<b>{suggestion.label}</b>{#if suggestion.note}<span>{suggestion.note}</span>{/if}{#if suggestion.group && !isGrouped}<small
              >{suggestion.group}</small
            >{/if}
        </li>
      {/each}
    </ul>
    {#if wordType === "file" && isCut}<p>Some files are not listed</p>{/if}
  </div>
{:else if isFileList && problem}
  <div class="list"><p role="alert">{problem}</p></div>
{/if}

<style>
  .list {
    position: absolute;
    z-index: 4;
    inset: auto -1px calc(100% + 4px);
    max-height: min(320px, 35dvh);
    padding: 4px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-medium);
    background: var(--background);
    box-shadow: var(--shadow-medium);
    overflow: hidden auto;
    font-size: 13px;
    animation: land 160ms var(--ease);

    @media (width < 720px) {
      font-size: 15px;
    }
  }

  li {
    height: 32px;
    padding: 0 8px;
    border-radius: var(--radius-tiny);
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    cursor: pointer;

    & :global(svg) {
      color: var(--text-tertiary);
    }

    &:hover,
    &[aria-selected="true"] {
      background: var(--fill);
    }

    @media (width < 720px) {
      height: 44px;
    }
  }

  .heading {
    height: 28px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: default;

    &:hover {
      background: none;
    }

    &:not(:first-child) {
      margin-top: 4px;
    }
  }

  small {
    flex: none;
    margin-left: auto;
    padding-left: 8px;
    font-size: 12px;
    color: var(--text-tertiary);
  }

  b,
  span {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  b {
    font-weight: 500;

    /* The name keeps its room beside a long description. */
    &:not(:last-child) {
      flex: none;
      max-width: 70%;
    }
  }

  span {
    min-width: 0;
    color: var(--text-tertiary);
  }

  p {
    padding: 6px 8px;
    color: var(--text-secondary);
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
