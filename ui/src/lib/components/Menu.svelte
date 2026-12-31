<script lang="ts" module>
  import type { IconName } from "./Icon.svelte";

  export type MenuItem =
    | { type: "heading"; label: string }
    | { type: "line" }
    | { type: "choice"; label: string; isChosen: boolean; note?: string; isDisabled?: boolean; choose: () => void }
    | { type: "action"; label: string; icon: IconName; isDisabled: boolean; run: () => void };
</script>

<script lang="ts">
  import Icon from "./Icon.svelte";

  /** Arrow keys move, Escape closes. The menu sits under or over the element it is put in, which needs a position. */
  let { label, items, side = "below", close }: { label: string; items: MenuItem[]; side?: "below" | "above"; close: () => void } = $props();

  function focusFirst(menu: HTMLElement): void {
    menu.querySelector<HTMLElement>("button:enabled")?.focus();
  }

  function moveFocus(menu: HTMLElement, step: 1 | -1): void {
    const buttons = [...menu.querySelectorAll<HTMLElement>("button:enabled")];
    const current = buttons.findIndex(button => button === document.activeElement);
    buttons[(current + step + buttons.length) % buttons.length]?.focus();
  }

  function handleKey(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
    if (event.key === "ArrowDown") moveFocus(event.currentTarget, 1);
    else if (event.key === "ArrowUp") moveFocus(event.currentTarget, -1);
    else if (event.key === "Escape") close();
    else return;
    event.preventDefault();
  }

  function handleClick(action: () => void): void {
    close();
    action();
  }
</script>

<div class={["menu", side]} role="menu" aria-label={label} tabindex="-1" onkeydown={handleKey} {@attach focusFirst}>
  {#each items as item, index (index)}
    {#if item.type === "heading"}
      <h3>{item.label}</h3>
    {:else if item.type === "line"}
      <hr />
    {:else if item.type === "choice"}
      <button type="button" role="menuitemradio" aria-checked={item.isChosen} disabled={item.isDisabled} onclick={() => handleClick(item.choose)}>
        <span class="check"
          >{#if item.isChosen}<Icon name="check" />{/if}</span
        >{item.label}{#if item.note}<small>{item.note}</small>{/if}
      </button>
    {:else}
      <button type="button" role="menuitem" disabled={item.isDisabled} onclick={() => handleClick(item.run)}><Icon name={item.icon} />{item.label}</button>
    {/if}
  {/each}
</div>

<style>
  .menu {
    position: absolute;
    z-index: 4;
    left: 0;
    width: 208px;
    padding: 4px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-medium);
    background: var(--background);
    box-shadow: var(--shadow-medium);
    outline: none;
    animation: land 160ms var(--ease);

    &.below {
      top: calc(100% + 4px);
    }

    &.above {
      bottom: calc(100% + 4px);
    }
  }

  h3 {
    height: 26px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-tertiary);
  }

  button {
    width: 100%;
    height: 30px;
    padding: 0 8px;
    border-radius: var(--radius-tiny);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    text-align: left;

    & :global(svg) {
      color: var(--text-tertiary);
    }

    &:hover:enabled,
    &:focus-visible {
      outline: none;
      background: var(--fill);
    }

    &:disabled {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 44px;
      font-size: 15px;
    }
  }

  .check {
    width: 16px;
    height: 16px;
    display: grid;
  }

  small {
    margin-left: auto;
    font-size: 12px;
    color: var(--text-tertiary);
  }

  hr {
    border: 0;
    border-top: 1px solid var(--border);
    margin: 4px -4px;
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
