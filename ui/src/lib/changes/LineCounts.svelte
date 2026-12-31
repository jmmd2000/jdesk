<script lang="ts">
  let { added, removed }: { added: number; removed: number } = $props();
</script>

<span class="added">+{added}</span><span class="removed">−{removed}</span>

<style>
  span {
    flex: none;
    min-width: 28px;
    font: 500 calc(12px * var(--text-scale)) var(--mono);
    letter-spacing: 0;
    text-align: right;

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  .added {
    color: var(--added);
  }

  .removed {
    color: var(--removed);
  }
</style>
