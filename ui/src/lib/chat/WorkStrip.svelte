<script lang="ts">
  import type { WorkBlock } from "$lib/chats/workStrip";

  /** The steps of the work as coloured blocks. The words beside it say the same. */
  let { blocks }: { blocks: WorkBlock[] } = $props();
</script>

<span aria-hidden="true">
  {#each blocks as { work, weight, isRunning }, index (index)}<i class={[work, { isRunning }]} style:flex-grow={weight}></i>{/each}
</span>

<style>
  span {
    flex: none;
    width: 132px;
    display: flex;
    gap: 2px;
    overflow: hidden;
  }

  i {
    flex: 1 1 0;
    min-width: 2px;
    height: 8px;
    border-radius: 2px;
    background: var(--colour);

    &.isRunning {
      background: repeating-linear-gradient(90deg, var(--colour) 0 3px, transparent 3px 6px);
    }
  }

  .read {
    --colour: var(--work-read);
  }

  .edit {
    --colour: var(--work-edit);
  }

  .run {
    --colour: var(--work-run);
  }

  .search {
    --colour: var(--work-search);
  }

  .artefact {
    --colour: var(--work-artefact);
  }

  .other {
    --colour: var(--work-other);
  }
</style>
