<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import ClosedBox from "$lib/components/ClosedBox.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";

  /** The foot of a chat that another program runs: it can be read here, and continued in a copy. New text shows while the chat is on screen. */
  let { chat }: { chat: ChatRow } = $props();

  const trust = new FolderTrust();
  let isContinuing = $state(false);
  let problem = $state<string | null>(null);
  let visibility = $state<DocumentVisibilityState>("visible");

  const isFollowing = $derived(helper.status === "ready" && visibility === "visible");

  $effect(() => {
    if (!isFollowing) return;
    void follow(chat.id);
    return () => void follow(null);
  });

  async function follow(chatID: string | null): Promise<void> {
    try {
      await helper.actions.followOutside(chatID);
    } catch (error) {
      // After a lost connection the chat is followed again.
      if (helper.status === "ready" && chatID !== null) problem = `New messages won't show. ${describeProblem(error)}.`;
    }
  }

  async function continueChat(): Promise<void> {
    if (chat.agent === null) return;
    isContinuing = true;
    problem = null;
    try {
      await trust.run(chat.folder, chat.agent, () => helper.actions.forkOutside(chat.id));
    } catch (error) {
      problem = `Not continued. ${describeProblem(error)}.`;
    } finally {
      isContinuing = false;
    }
  }
</script>

<svelte:document bind:visibilityState={visibility} />

<ClosedBox title="Read-only." detail={chat.agent ? `Started in ${agentNames[chat.agent]}, outside jdesk.` : "Started outside jdesk."} {problem}>
  {#snippet above()}<TrustQuestion {trust} />{/snippet}
  {#snippet action()}<Button variant="primary" disabled={isContinuing} onclick={continueChat}>Continue in a copy</Button>{/snippet}
</ClosedBox>
