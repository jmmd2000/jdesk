<script lang="ts">
  import { hasClearOptions } from "$lib/chats/approvals";
  import type { OpenRequest } from "$lib/data/rowStore";
  import { pageLog } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { describeError } from "$lib/pageLog/pageLines";
  import ApprovalCard from "./ApprovalCard.svelte";
  import QuestionCard from "./QuestionCard.svelte";
  import RefusalCard from "./RefusalCard.svelte";

  /** An approval or a question. One that can't be drawn doesn't take the page down with it. `hasKeys` is for the one approval that Y and N answer. */
  let { request, chat, isOnDesk = false, hasKeys = false }: { request: OpenRequest; chat: ChatRow; isOnDesk?: boolean; hasKeys?: boolean } = $props();

  function noteFailure(error: unknown): void {
    console.error("A request could not be drawn", error);
    pageLog.note(describeError("a request of an agent could not be drawn", error));
  }
</script>

<svelte:boundary onerror={noteFailure}>
  {#if request.type === "question"}
    <QuestionCard question={request.row} {chat} {isOnDesk} />
  {:else if request.row.answered_at !== null || hasClearOptions(request.row.options)}
    <ApprovalCard approval={request.row} {chat} {isOnDesk} {hasKeys} />
  {:else}
    <RefusalCard {request} {chat} {isOnDesk} />
  {/if}
  {#snippet failed()}
    <RefusalCard {request} {chat} {isOnDesk} />
  {/snippet}
</svelte:boundary>
