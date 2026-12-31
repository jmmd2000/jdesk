<script lang="ts" module>
  import type { Agent } from "$lib/messages/rows";
  import type { IconName } from "./Icon.svelte";

  export type MenuItem =
    | { type: "heading"; label: string; agent?: Agent; note?: string }
    | { type: "line" }
    /** One of a group. */
    | { type: "choice"; label: string; isChosen: boolean; note?: string; isDisabled?: boolean; choose: () => void }
    /** On or off by itself. */
    | { type: "toggle"; label: string; isOn: boolean; toggle: () => void }
    | { type: "action"; label: string; icon: IconName; isDisabled: boolean; run: () => void };
</script>

<script lang="ts">
  import AgentMark from "./AgentMark.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    label: string;
    items: MenuItem[];
    side?: "below" | "above";
    /** A wide menu is for groups of choices, each under its own heading. */
    isWide?: boolean;
    /** The menu lines up with the end of the element it is put in, for one near the right edge. */
    isAtEnd?: boolean;
    close: () => void;
  }

  /** Arrow keys move, Escape closes. The menu sits under or over the element it is put in, which needs a position. */
  let { label, items, side = "below", isWide = false, isAtEnd = false, close }: Props = $props();

  function focusChosen(menu: HTMLElement): void {
    const chosen = menu.querySelector<HTMLElement>("[aria-checked=true]:enabled");
    (chosen ?? menu.querySelector<HTMLElement>("button:enabled"))?.focus();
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

<div class={["menu", side, { wide: isWide, atEnd: isAtEnd }]} role="menu" aria-label={label} tabindex="-1" onkeydown={handleKey} {@attach focusChosen}>
  {#each items as item, index (index)}
    {#if item.type === "heading"}
      <h3>
        {#if item.agent}<AgentMark agent={item.agent} />{/if}{item.label}{#if item.note}<small>{item.note}</small>{/if}
      </h3>
    {:else if item.type === "line"}
      <hr />
    {:else if item.type === "choice"}
      <button type="button" role="menuitemradio" aria-checked={item.isChosen} disabled={item.isDisabled} onclick={() => handleClick(item.choose)}>
        <span class="check"
          >{#if item.isChosen}<Icon name="check" />{/if}</span
        >{item.label}{#if item.note}<small>{item.note}</small>{/if}
      </button>
    {:else if item.type === "toggle"}
      <button type="button" role="menuitemcheckbox" aria-checked={item.isOn} onclick={() => handleClick(item.toggle)}>
        <span class="check"
          >{#if item.isOn}<Icon name="check" />{/if}</span
        >{item.label}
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
    max-height: 40dvh;
    padding: 4px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-medium);
    background: var(--background);
    box-shadow: var(--shadow-medium);
    outline: none;
    overflow: hidden auto;
    animation: land 160ms var(--ease);

    &.below {
      top: calc(100% + 4px);
    }

    &.above {
      bottom: calc(100% + 4px);
    }

    &.atEnd {
      left: auto;
      right: 0;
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

  .wide {
    width: min(304px, 100vw - 32px);

    & h3 {
      height: 30px;
      gap: 8px;
      color: var(--text-secondary);

      &:not(:first-child) {
        margin-top: 4px;
        border-top: 1px solid var(--border);
      }
    }

    & h3 small {
      font-weight: 400;
    }

    & button {
      height: 32px;
      padding-left: 26px;
      font-size: 13.5px;

      &[aria-checked="true"] {
        background: var(--fill);
        font-weight: 500;
      }

      @media (width < 720px) {
        height: 44px;
        font-size: 15px;
      }
    }

    & .check {
      order: 1;
      margin-left: auto;
    }
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
