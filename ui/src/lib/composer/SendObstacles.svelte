<script lang="ts">
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { chatCopies } from "$lib/outside/chatCopies.svelte";
  import OpenElsewhere from "$lib/outside/OpenElsewhere.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import type { ChatSender } from "./chatSender.svelte";

  interface Props {
    chat: ChatRow;
    sender: ChatSender;
    /** Messages wait in the chat's queue, because another program has the chat open. */
    isQueueHeld?: boolean;
    /** What went wrong with closing the other program. */
    problem: string | null;
    /** Sends again what was held up. */
    resend: () => Promise<void>;
  }

  /** What a message has to get past before it goes out: a folder that is not trusted, or another program that has the chat open. */
  let { chat, sender, isQueueHeld = false, problem = $bindable(), resend }: Props = $props();

  let isTrying = $state(false);

  async function retry(): Promise<void> {
    isTrying = true;
    await resend();
    isTrying = false;
  }

  /** Closes the program that has the chat open, and then sends what it held up. */
  async function takeOver(holder: string): Promise<void> {
    isTrying = true;
    problem = null;
    try {
      await helper.actions.closeHolder(chat.id, holder);
    } catch (error) {
      isTrying = false;
      problem = `Not sent. ${describeProblem(error)}.`;
      return;
    }
    await retry();
  }

  async function copy(): Promise<void> {
    isTrying = true;
    const isMade = await chatCopies.make(chat);
    isTrying = false;
    if (isMade) await retry();
  }
</script>

<TrustQuestion trust={sender.trust} />
{#if chatCopies.chatID === chat.id}
  <TrustQuestion trust={chatCopies.trust} />
  {#if chatCopies.problem}<p role="alert">{chatCopies.problem}</p>{/if}
{/if}
{#if sender.isRefused || isQueueHeld}<OpenElsewhere chatID={chat.id} isBusy={isTrying} {retry} {copy} {takeOver} />{/if}

<style>
  p {
    margin-bottom: 8px;
    padding: 0 14px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }
</style>
