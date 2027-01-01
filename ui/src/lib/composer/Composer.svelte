<script lang="ts">
  import { onMount, tick, type Snippet } from "svelte";
  import { canDropRecalled, recallMessage } from "$lib/chats/lastMessage";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import AttachmentChip from "$lib/components/AttachmentChip.svelte";
  import type { NewMessage } from "$lib/data/helperActions";
  import { describeSendProblem } from "$lib/data/problems";
  import { ConnectionLostError } from "$lib/data/rpcSocket";
  import type { Agent, SlashCommand } from "$lib/messages/rows";
  import { sendKey } from "$lib/preferences.svelte";
  import { isShortcut } from "$lib/shortcuts";
  import { draftFor } from "./drafts.svelte";
  import SendButtons, { type StopAction } from "./SendButtons.svelte";
  import Suggestions from "./Suggestions.svelte";

  interface Props {
    /** Names the draft that is kept while another screen is open. */
    draftKey: string;
    placeholder: string;
    /** What `/` lists. */
    commands: SlashCommand[];
    agent: Agent | null;
    /** The folder whose files `@` lists. */
    folder: string;
    /** The box is ready to type in when it appears. A touch screen is left out, because its keyboard would cover the chat. */
    hasFocus: boolean;
    /** What the up arrow puts in the empty box. */
    lastMessage?: string | null;
    /** What went wrong with something other than sending. */
    problem?: string | null;
    /**
     * Returns false when the message was not sent and there is nothing to say about it. `isOtherWay` asks for what the setting for a message to
     * a working agent does not say.
     */
    send: (message: NewMessage, isOtherWay: boolean, promptID?: string) => Promise<boolean>;
    showSending?: boolean;
    /** Called while a message is typed, and not for a draft that was only opened. */
    ontyping?: () => void;
    pickers?: Snippet;
    /** How to stop the turn that runs. Null when none does. */
    stop?: StopAction | null;
  }

  let { draftKey, placeholder, commands, agent, folder, hasFocus, lastMessage = null, problem = $bindable(null), send, showSending = false, ontyping, pickers, stop = null }: Props = $props();

  // A box belongs to one chat for as long as it exists.
  // svelte-ignore state_referenced_locally
  const draft = draftFor(draftKey);
  let isSending = $state(false);
  let isFocused = $state(false);
  let cursor = $state(0);
  let activeID = $state<string | null>(null);
  let box: HTMLTextAreaElement;
  let fileField: HTMLInputElement;
  let suggestions = $state<Suggestions>();
  let isDragging = $state(false);
  /** The last message, once it was put in the box. */
  let recalled = $state<string | null>(null);
  const listID = $props.id();
  const isTouch = matchMedia("(pointer: coarse)").matches;

  // The box grows with its text, up to a third of the window.
  $effect(() => {
    void draft.text;
    box.style.height = "auto";
    box.style.height = `${Math.min(box.scrollHeight, window.innerHeight / 3)}px`;
  });

  onMount(() => {
    if (hasFocus && !isTouch) box.focus();
  });

  /** Sends what is in the box. */
  export async function submit(isOtherWay = false): Promise<void> {
    const text = draft.text.trim();
    const { attachments } = draft;
    if ((text === "" && attachments.length === 0) || draft.isAdding || isSending) return;
    isSending = true;
    problem = null;
    try {
      if (showSending) {
        await sendFromChat({ text, attachments }, isOtherWay);
        return;
      }
      const isSent = await send({ text, attachments }, isOtherWay);
      if (!isSent) return;
      draft.forgetPromptID();
      recalled = null;
      // What was typed or added while the message was on its way stays.
      if (draft.text.trim() === text) draft.text = "";
      draft.remove(attachments);
    } catch (error) {
      problem = describeSendProblem(error);
    } finally {
      isSending = false;
    }
  }

  async function sendFromChat(message: NewMessage, isOtherWay: boolean): Promise<void> {
    const attempt = draft.beginSending(message);
    recalled = null;
    if (!isTouch) box.focus();
    try {
      if (await send({ text: attempt.text, attachments: attempt.attachments }, isOtherWay, attempt.id)) {
        draft.confirm(attempt.id);
        draft.forgetPromptID();
      } else {
        draft.refuse(attempt);
      }
    } catch (error) {
      // A row that already came back proves the send even when the reply is lost.
      if (draft.sending?.id === attempt.id) draft.putBack(attempt, error instanceof ConnectionLostError && error.wasSent);
      throw error;
    }
  }

  async function attach(files: File[]): Promise<void> {
    if (files.length > 0) problem = await draft.addFiles(files);
  }

  async function attachPicked(): Promise<void> {
    const files = [...(fileField.files ?? [])];
    // The same file can be picked again after it was removed.
    fileField.value = "";
    await attach(files);
    if (!isTouch) box.focus();
  }

  /** Some apps copy a picture of the text beside the text itself, and then the text is what is wanted. */
  async function attachPasted(event: ClipboardEvent): Promise<void> {
    const files = [...(event.clipboardData?.files ?? [])];
    if (files.length === 0 || event.clipboardData?.types.includes("text/plain")) return;
    event.preventDefault();
    await attach(files);
  }

  /** Files can be dropped anywhere in the window. Without this the browser would open them in place of the app. */
  function allowDrop(event: DragEvent): void {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    isDragging = true;
  }

  function endDrag(event: DragEvent): void {
    if (event.relatedTarget === null) isDragging = false;
  }

  async function attachDropped(event: DragEvent): Promise<void> {
    isDragging = false;
    const files = [...(event.dataTransfer?.files ?? [])];
    if (files.length === 0) return;
    event.preventDefault();
    await attach(files);
  }

  function readCursor(): void {
    cursor = box.selectionStart;
  }

  /** The box also loses the focus while Svelte takes it off the page, and nothing may change just then. */
  function handleBlur(): void {
    queueMicrotask(() => (isFocused = document.activeElement === box));
  }

  function handleInput(): void {
    readCursor();
    if (draft.text === "") recalled = null;
    // The same words typed again in an empty box are a new message.
    if (draft.text === "" && draft.attachments.length === 0) draft.forgetPromptID();
    if (draft.text.trim() !== "") ontyping?.();
  }

  async function placeText(newText: string, newCursor: number): Promise<void> {
    draft.text = newText;
    await tick();
    box.setSelectionRange(newCursor, newCursor);
    readCursor();
  }

  /** The up arrow brings the last message back, and the down arrow takes it out again. Returns true when the key did one of them. */
  function handleRecallKey(event: KeyboardEvent): boolean {
    if (event.shiftKey || event.isComposing) return false;
    const state = { text: draft.text, hasFiles: draft.attachments.length > 0 || draft.isAdding, isCursorAtEnd: box.selectionStart === draft.text.length, recalled };
    if (isShortcut(event, "lastMessage")) {
      const text = recallMessage(state, lastMessage);
      if (text === null) return false;
      recalled = text;
      void placeText(text, text.length);
      return true;
    }
    if (!isShortcut(event, "dropLastMessage") || !canDropRecalled(state)) return false;
    recalled = null;
    draft.forgetPromptID();
    void placeText("", 0);
    return true;
  }

  /**
   * Enter sends, or Ctrl+Enter by the setting. Alt+Enter sends the other way, and Shift+Enter starts a new line. On a touch keyboard, which has no Shift+Enter, Enter starts a new line.
   * Escape leaves the box, so the keys of an approval work.
   */
  function handleKey(event: KeyboardEvent): void {
    if (suggestions?.handleKey(event) || handleRecallKey(event)) {
      event.preventDefault();
      return;
    }
    if (isShortcut(event, "leaveBox")) box.blur();
    if (event.key !== "Enter" || event.shiftKey || event.isComposing || isTouch) return;
    const isOtherWay = isShortcut(event, "sendOtherWay");
    const isNewLine = sendKey.current === "controlEnter" && !isOtherWay && !isShortcut(event, "sendWithControl");
    if (isNewLine) return;
    event.preventDefault();
    void submit(isOtherWay);
  }
</script>

<svelte:window ondragover={allowDrop} ondragleave={endDrag} ondrop={attachDropped} />
<svelte:document onselectionchange={readCursor} />

{#if problem}<p role="alert">{problem}</p>{/if}
<div class={["box", { dragging: isDragging }]} style:--agent-colour={agent ? `var(--agent-${agent})` : null}>
  <!-- A message that came back is whole, so nothing in it is suggested for. -->
  {#if isFocused && draft.text !== recalled}<Suggestions text={draft.text} {cursor} {commands} {agent} {folder} {listID} bind:activeID pick={placeText} bind:this={suggestions} />{/if}
  {#if draft.attachments.length > 0}
    <ul>
      {#each draft.attachments as attachment (attachment)}
        <li><AttachmentChip {attachment} remove={() => draft.remove([attachment])} /></li>
      {/each}
    </ul>
  {/if}
  <textarea
    rows="1"
    aria-label="Message"
    aria-autocomplete="list"
    aria-controls={activeID === null ? undefined : listID}
    aria-activedescendant={activeID}
    {placeholder}
    bind:this={box}
    bind:value={draft.text}
    onfocus={() => (isFocused = true)}
    onblur={handleBlur}
    oninput={handleInput}
    onpaste={attachPasted}
    onkeydown={handleKey}></textarea>
  <div class="actions">
    <input type="file" multiple hidden bind:this={fileField} onchange={attachPicked} />
    <Button variant="quiet" isSquare aria-label="Attach" onclick={() => fileField.click()}><Icon name="clip" /></Button>
    <SendButtons {stop} isEmpty={draft.text.trim() === "" && draft.attachments.length === 0} canSend={!isSending && !draft.isAdding} send={() => void submit()} />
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
    grid-template: "files files" auto "text text" auto "pickers actions" auto / minmax(0, 1fr) auto;

    &:has(textarea:focus-visible),
    &.dragging {
      border-color: var(--agent-colour, var(--accent));
      box-shadow: 0 0 0 3px color-mix(in oklab, var(--agent-colour, var(--accent)) 18%, transparent);
    }

    /* The buttons have no room beside the pickers. */
    @container (width < 460px) {
      grid-template: "files files" auto "text actions" auto "pickers pickers" auto / minmax(0, 1fr) auto;
    }

    @media (width < 720px) {
      padding: 4px 4px 4px 14px;
      grid-template: "files files" auto "text actions" auto "pickers pickers" auto / minmax(0, 1fr) auto;
    }
  }

  ul {
    grid-area: files;
    max-height: 30dvh;
    margin: 0 4px 10px 0;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    overflow: hidden auto;

    @media (width < 720px) {
      margin: 8px 8px 4px -4px;
    }
  }

  li {
    min-width: 0;
  }

  textarea {
    grid-area: text;
    min-height: 40px;
    padding: 0;
    border: 0;
    outline: 0;
    resize: none;
    caret-color: var(--agent-colour, var(--accent));
    background: none;

    &::placeholder {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      min-height: 44px;
      padding: 10px 0;
      font-size: calc(16px * var(--text-scale));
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
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
