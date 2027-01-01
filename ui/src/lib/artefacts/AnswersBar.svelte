<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import StatusLine from "$lib/components/StatusLine.svelte";
  import type { Answers } from "$lib/messages/rows";
  import { isSameAnswers } from "./answers";

  interface Props {
    /** What the page in the frame has said. */
    answers: Answers;
    /** What last went to the chat. */
    sent: Answers | null;
    hasFailedToSave: boolean;
    /** The chat takes no messages. */
    isArchived: boolean;
    onview: () => void;
  }

  /** The line under a page that has answers for its chat. */
  let { answers, sent, hasFailedToSave, isArchived, onview }: Props = $props();

  const count = $derived(Object.keys(answers).length);
  const status = $derived.by(() => {
    if (hasFailedToSave) return "Not saved";
    if (sent === null) return "";
    return isSameAnswers(answers, sent) ? "Sent" : "Changed since you sent them";
  });
</script>

{#if isArchived}
  <StatusLine title="Archived" isAtFoot />
{:else if count > 0}
  <StatusLine title={count === 1 ? "1 answer" : `${count} answers`} isAtFoot>
    {status}
    {#snippet action()}<Button onclick={onview}>View</Button>{/snippet}
  </StatusLine>
{/if}
