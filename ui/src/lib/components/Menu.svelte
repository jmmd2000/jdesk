<script lang="ts" module>
  import type { Agent } from "$lib/messages/rows";
  import type { IconName } from "./Icon.svelte";

  export type MenuItem =
    | { type: "heading"; label: string; agent?: Agent; note?: string }
    | { type: "line" }
    /** One of a group. */
    | {
        type: "choice";
        label: string;
        isChosen: boolean;
        agent?: Agent;
        note?: string;
        isDisabled?: boolean;
        /** A star beside the choice. It leaves the menu open. */
        favourite?: { isOn: boolean; toggle: () => void };
        choose: () => void;
      }
    /** On or off by itself. */
    | { type: "toggle"; label: string; isOn: boolean; toggle: () => void }
    /** The same, with a switch. It leaves the menu open, so what it changes can be seen. */
    | { type: "switch"; label: string; isOn: boolean; toggle: () => void }
    | { type: "action"; label: string; icon?: IconName; isDisabled: boolean; run: () => void };
</script>

<script lang="ts">
  import AgentMark from "./AgentMark.svelte";
  import Icon from "./Icon.svelte";
  import SwitchMark from "./SwitchMark.svelte";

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

  /** Arrow keys move, F turns the star of the choice on or off, and Escape closes. The menu sits under or over the element it is put in, which needs a position. */
  let { label, items, side = "below", isWide = false, isAtEnd = false, close }: Props = $props();

  function focusChosen(menu: HTMLElement): void {
    const chosen = menu.querySelector<HTMLElement>("[aria-checked=true]:enabled");
    (chosen ?? menu.querySelector<HTMLElement>("button:enabled"))?.focus();
  }

  function moveFocus(menu: HTMLElement, step: 1 | -1): void {
    const buttons = [...menu.querySelectorAll<HTMLElement>("button:enabled:not(.star)")];
    const current = buttons.findIndex(button => button === document.activeElement);
    buttons[(current + step + buttons.length) % buttons.length]?.focus();
  }

  function handleKey(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
    if (event.key === "ArrowDown") moveFocus(event.currentTarget, 1);
    else if (event.key === "ArrowUp") moveFocus(event.currentTarget, -1);
    else if (event.key === "Escape") close();
    else if (event.key === "f" && document.activeElement?.nextElementSibling instanceof HTMLButtonElement) document.activeElement.nextElementSibling.click();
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
      <div class="row" role="none">
        <button type="button" role="menuitemradio" aria-checked={item.isChosen} disabled={item.isDisabled} onclick={() => handleClick(item.choose)}>
          <span class="check"
            >{#if item.isChosen}<Icon name="check" />{/if}</span
          >{#if item.agent}<span class="mark"><AgentMark agent={item.agent} /></span>{/if}{item.label}{#if item.note}<small>{item.note}</small>{/if}
        </button>
        {#if item.favourite}
          <button type="button" role="menuitemcheckbox" class="star" tabindex="-1" aria-checked={item.favourite.isOn} aria-label="Favourite {item.label}" onclick={item.favourite.toggle}
            ><Icon name="star" /></button
          >
        {/if}
      </div>
    {:else if item.type === "toggle"}
      <button type="button" role="menuitemcheckbox" aria-checked={item.isOn} onclick={() => handleClick(item.toggle)}>
        <span class="check"
          >{#if item.isOn}<Icon name="check" />{/if}</span
        >{item.label}
      </button>
    {:else if item.type === "switch"}
      <button type="button" role="menuitemcheckbox" class="switch" aria-checked={item.isOn} onclick={item.toggle}>{item.label}<SwitchMark isOn={item.isOn} /></button>
    {:else}
      <button type="button" role="menuitem" disabled={item.isDisabled} onclick={() => handleClick(item.run)}
        >{#if item.icon}<Icon name={item.icon} />{/if}{item.label}</button
      >
    {/if}
  {/each}
</div>

<style>
  .menu {
    position: absolute;
    z-index: 4;
    left: 0;
    width: max-content;
    min-width: 208px;
    max-width: calc(100vw - 32px);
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
    font-size: calc(12px * var(--text-scale));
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
    font-size: calc(13px * var(--text-scale));
    text-align: left;
    white-space: nowrap;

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
      font-size: calc(15px * var(--text-scale));
    }
  }

  .switch {
    justify-content: space-between;
  }

  .row {
    position: relative;
  }

  .star {
    position: absolute;
    top: 0;
    right: 0;
    width: 32px;
    padding: 0;
    justify-content: center;
    opacity: 0;

    &[aria-checked="true"] {
      opacity: 1;

      & :global(svg) {
        color: var(--text);
        fill: currentColor;
      }
    }

    .row:hover &,
    .row:focus-within & {
      opacity: 1;
    }

    &:hover :global(svg) {
      color: var(--text);
    }

    @media (pointer: coarse) {
      width: 44px;
      opacity: 1;
    }
  }

  .check {
    width: 16px;
    height: 16px;
    display: grid;
  }

  small {
    margin-left: auto;
    padding-left: 16px;
    font-size: calc(12px * var(--text-scale));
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
      padding-left: 30px;
      font-size: calc(13.5px * var(--text-scale));

      &[aria-checked="true"] {
        background: var(--fill);
        font-weight: 500;
      }

      @media (width < 720px) {
        height: 44px;
        font-size: calc(15px * var(--text-scale));
      }
    }

    & .check {
      order: 1;
      margin-left: auto;

      &:empty {
        display: none;
      }
    }

    & button:has(small) .check {
      margin-left: 0;
    }

    /* The star has its own place at the end of the row. */
    & .row:has(.star) button:first-child {
      padding-right: 34px;
    }

    & .star {
      padding: 0;

      &[aria-checked="true"] {
        background: none;
      }
    }

    & .mark {
      margin-left: -22px;
    }
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
