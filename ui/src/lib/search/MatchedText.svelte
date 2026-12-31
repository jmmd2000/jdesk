<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import type { SearchHit } from "$lib/messages/replies";

  /** A text with the parts that match marked. */
  let { pieces }: { pieces: SearchHit["snippet"] } = $props();
</script>

{#each pieces as piece, index (index)}{#if piece.is_match}<mark>{showUnseen(piece.text)}</mark>{:else}{showUnseen(piece.text)}{/if}{/each}

<style>
  mark {
    border-radius: 3px;
    background: var(--accent-ring);
    box-shadow: 0 0 0 1px var(--accent-ring);
    font-weight: 600;
    color: var(--text);
  }
</style>
