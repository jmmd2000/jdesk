<script lang="ts">
  import TurnStatus from "$lib/chat/TurnStatus.svelte";
  import { agentNames } from "$lib/chats/labels";
  import { findNoteTurn } from "$lib/chats/notes";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import NoteText from "./NoteText.svelte";

  const chat = $derived(openChat.row);
  const note = $derived(chat && helper.rows.newestNote(candidate => candidate.chat_id === chat.id));
  const noteTurn = $derived(chat && findNoteTurn(helper.rows.chatRows(chat.id)));

  const trust = new FolderTrust();
  /** What went wrong, and in which chat. */
  let problem = $state.raw<{ chatID: string; text: string } | null>(null);

  // The question is about the chat that was open.
  $effect(() => {
    void chat?.id;
    return () => trust.request?.answer(false);
  });

  /** A chat that sleeps is woken for it, and its folder is checked at each start. */
  async function write({ id, folder, agent }: ChatRow): Promise<void> {
    if (agent === null) return;
    problem = null;
    try {
      await trust.run(folder, agent, () => helper.actions.writeNote(id));
    } catch (error) {
      problem = { chatID: id, text: `The note isn't written. ${describeProblem(error)}.` };
    }
  }
</script>

<Panel panel="note" note={note ? `${agentNames[note.agent]} · ${formatWhen(note.written_at, clock.minute)}` : undefined}>
  {#snippet controls()}
    {#if chat?.agent && chat.source === "live" && chat.archived_at === null && !noteTurn}<span><Button isSmall disabled={chat.state !== "idle"} onclick={() => write(chat)}>Write</Button></span>{/if}
  {/snippet}

  <div class="content">
    <TrustQuestion {trust} />
    {#if problem && problem.chatID === chat?.id}<p role="alert">{problem.text}</p>{/if}
    {#if noteTurn}<div class="writing"><TurnStatus label="Writing" startedAt={noteTurn.started_at} tone="accent" /></div>{/if}
    {#if note}
      <NoteText raw={note.raw} />
    {:else if !noteTurn}
      <p>{chat ? "No note yet" : "No open chat"}</p>
    {/if}
  </div>
</Panel>

<style>
  span {
    margin-left: auto;
    padding-right: 4px;
  }

  .content {
    padding: 0 8px 4px;
  }

  .writing {
    margin-bottom: 4px;
  }

  p {
    padding: 4px 0;
    font-size: 13px;
    color: var(--text-tertiary);

    &[role="alert"] {
      color: var(--text-secondary);
    }
  }
</style>
