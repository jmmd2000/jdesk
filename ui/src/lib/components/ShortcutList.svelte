<script lang="ts">
  import { sendKey, whileWorking } from "$lib/preferences.svelte";
  import { shortcutLabel, shortcutRows } from "$lib/shortcuts";
</script>

<dl>
  {#each shortcutRows(whileWorking.current === "now", sendKey.current === "enter" ? "send" : "sendWithControl") as { label, names } (label)}
    <div>
      <dt>{label}</dt>
      {#each names as name (name)}<dd><kbd>{shortcutLabel(name)}</kbd></dd>{/each}
    </div>
  {/each}
</dl>

<style>
  dl {
    margin: 0;
  }

  div {
    min-height: 32px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: calc(13.5px * var(--text-scale));
  }

  dt {
    margin-right: auto;
  }

  dd {
    margin: 0;
  }

  kbd {
    padding: 2px 6px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-tiny);
    font: 500 calc(11.5px * var(--text-scale))/1.5 var(--mono);
    letter-spacing: 0;
    white-space: nowrap;
    color: var(--text-secondary);
  }
</style>
