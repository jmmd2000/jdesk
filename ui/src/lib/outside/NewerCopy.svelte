<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import StatusLine from "$lib/components/StatusLine.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import { SessionReader } from "./sessionReader.svelte";

  /** Says when a chat that was loaded from outside has changed there since. A chat that is read is kept in step instead. */
  let { chat }: { chat: ChatRow } = $props();

  const reader = new SessionReader();
  const session = $derived(helper.rows.findSessionOf(chat.id));
  const isChanged = $derived(session !== undefined && session.updated_after_load !== null && session.updated_at > session.updated_after_load);
</script>

{#if session && isChanged}
  <StatusLine title="Changed outside jdesk.">
    {reader.problem ?? `${agentNames[session.agent]} has a newer copy of this chat, from ${formatWhen(session.updated_at, clock.minute)}.`}
    {#snippet action()}<Button disabled={reader.isReading} onclick={() => reader.read(session)}>Bring it in</Button>{/snippet}
  </StatusLine>
  {#if reader.trust.request}<div><TrustQuestion trust={reader.trust} /></div>{/if}
{/if}

<style>
  div {
    max-width: calc(var(--chat-width) + 48px);
    margin: 0 auto;
    padding: 12px 24px 0;

    @media (width < 720px) {
      padding: 12px 16px 0;
    }
  }
</style>
