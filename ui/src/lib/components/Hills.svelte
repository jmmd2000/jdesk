<script lang="ts">
  import hills from "$lib/assets/hills.png";

  /** Where this piece of the window starts, as a CSS length. Each piece shows its own part of one picture, so the hills run on across them. */
  let { left = "0px" }: { left?: string } = $props();
</script>

<div style:mask-image="url({hills})" style:mask-position="calc(-1 * {left}) bottom"></div>

<style>
  div {
    flex: 1 1 0;
    min-height: 0;
    background: var(--hills);
    mask-size: 3840px 396px;
    mask-repeat: repeat-x;
    pointer-events: none;
  }
</style>
