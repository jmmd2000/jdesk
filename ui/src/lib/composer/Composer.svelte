<script lang="ts">
  import { onMount, tick, type Snippet } from "svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { describeProblem } from "$lib/data/problems";
  import type { SlashCommand } from "$lib/messages/rows";
  import { drafts } from "./drafts";
  import Suggestions from "./Suggestions.svelte";

  interface Props {
    /** Names the text that is kept while another screen is open. */
    draftKey: string;
    placeholder: string;
    /** What `/` lists. */
    commands: SlashCommand[];
    /** The folder whose files `@` lists. */
    folder: string;
    /** The box is ready to type in when it appears. A touch screen is left out, because its keyboard would cover the chat. */
    hasFocus: boolean;
    /** What went wrong with something other than sending. */
    problem?: string | null;
    /** Returns false when the message was not sent and there is nothing to say about it. */
    send: (text: string) => Promise<boolean>;
    pickers?: Snippet;
    actions?: Snippet;
  }

  let { draftKey, placeholder, commands, folder, hasFocus, problem = $bindable(null), send, pickers, actions }: Props = $props();

  // A box belongs to one chat for as long as it exists.
  // svelte-ignore state_referenced_locally
  let text = $state(drafts.get(draftKey) ?? "");
  let isSending = $state(false);
  let isFocused = $state(false);
  let cursor = $state(0);
  let activeID = $state<string | null>(null);
  let box: HTMLTextAreaElement;
  let suggestions = $state<Suggestions>();
  const listID = $props.id();
  const isTouch = matchMedia("(pointer: coarse)").matches;

  $effect(() => {
    drafts.set(draftKey, text);
  });

  // The box grows with its text, up to a third of the window.
  $effect(() => {
    void text;
    box.style.height = "auto";
    box.style.height = `${Math.min(box.scrollHeight, window.innerHeight / 3)}px`;
  });

  onMount(() => {
    if (hasFocus && !isTouch) box.focus();
  });

  async function submit(): Promise<void> {
    const message = text.trim();
    if (message === "" || isSending) return;
    isSending = true;
    problem = null;
    try {
      const isSent = await send(message);
      // What was typed while the message was on its way stays.
      if (isSent && text.trim() === message) text = "";
      // The box can be gone by now, and then nothing else saves its text.
      drafts.set(draftKey, text);
    } catch (error) {
      problem = `Not sent. ${describeProblem(error)}.`;
    } finally {
      isSending = false;
    }
  }

  function readCursor(): void {
    cursor = box.selectionStart;
  }

  async function placeSuggestion(newText: string, newCursor: number): Promise<void> {
    text = newText;
    await tick();
    box.setSelectionRange(newCursor, newCursor);
    readCursor();
  }

  /** Enter sends and Shift+Enter starts a new line. On a touch keyboard, which has no Shift+Enter, Enter starts a new line. */
  function handleKey(event: KeyboardEvent): void {
    if (suggestions?.handleKey(event)) {
      event.preventDefault();
      return;
    }
    if (event.key !== "Enter" || event.shiftKey || event.isComposing || isTouch) return;
    event.preventDefault();
    void submit();
  }
</script>

<svelte:document onselectionchange={readCursor} />

{#if problem}<p role="alert">{problem}</p>{/if}
<div class="box">
  {#if isFocused}<Suggestions {text} {cursor} {commands} {folder} {listID} bind:activeID pick={placeSuggestion} bind:this={suggestions} />{/if}
  <textarea
    rows="1"
    aria-label="Message"
    aria-autocomplete="list"
    aria-controls={activeID === null ? undefined : listID}
    aria-activedescendant={activeID}
    {placeholder}
    bind:this={box}
    bind:value={text}
    bind:focused={isFocused}
    oninput={readCursor}
    onkeydown={handleKey}></textarea>
  <div class="actions">
    {@render actions?.()}
    <Button variant="primary" isSquare aria-label="Send" disabled={isSending} onclick={submit}><Icon name="up" /></Button>
  </div>
  <div class="pickers">{@render pickers?.()}</div>
</div>

<style>
  .box {
    position: relative;
    padding: 12px 10px 10px 14px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-large);
    background: var(--background);
    box-shadow: var(--shadow-medium);
    display: grid;
    grid-template: "text text" auto "pickers actions" auto / minmax(0, 1fr) auto;

    &:has(textarea:focus-visible) {
      border-color: var(--text-tertiary);
    }

    @media (width < 720px) {
      padding: 4px 4px 4px 14px;
      grid-template: "text actions" auto "pickers pickers" auto / minmax(0, 1fr) auto;
    }
  }

  textarea {
    grid-area: text;
    min-height: 40px;
    padding: 0;
    border: 0;
    outline: 0;
    resize: none;
    background: none;

    &::placeholder {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      min-height: 44px;
      padding: 10px 0;
      font-size: 16px;
    }
  }

  .actions {
    grid-area: actions;
    align-self: end;
    display: flex;
    gap: 8px;
  }

  .pickers {
    grid-area: pickers;
    position: relative;
    margin-left: -8px;
    display: flex;
    align-items: center;
    gap: 2px;

    @media (width < 720px) {
      margin-left: -10px;
    }
  }

  p {
    margin-bottom: 8px;
    padding: 0 14px;
    font-size: 13px;
    color: var(--text-secondary);
  }
</style>
