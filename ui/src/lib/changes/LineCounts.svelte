<script lang="ts">
  let { added, removed }: { added: number; removed: number } = $props();
</script>

<span class="added">+{added}</span><span class="removed">−{removed}</span>

<style>
  span {
    flex: none;
    min-width: 28px;
    font: 500 12px var(--mono);
    letter-spacing: 0;
    text-align: right;

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  .added {
    color: var(--added);
  }

  .removed {
    color: var(--removed);
  }
</style>
