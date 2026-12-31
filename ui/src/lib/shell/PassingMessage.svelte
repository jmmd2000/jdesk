<script lang="ts">
  import { passingMessages } from "./passingMessage.svelte";

  const message = $derived(passingMessages.current);
  let isPointedAt = $state(false);
  let hasFocus = $state(false);

  $effect(() => {
    if (!message) return;
    if (isPointedAt || hasFocus) passingMessages.hold();
    else passingMessages.release();
  });

  // The element goes without telling that the pointer and the focus left it.
  $effect(() => {
    if (message) return;
    isPointedAt = false;
    hasFocus = false;
  });
</script>

<!-- The place is always there, because a screen reader only reads what is added to a place it knows. -->
<div class="place" role="status">
  {#if message}
    <div
      class="message"
      role="presentation"
      onpointerenter={() => (isPointedAt = true)}
      onpointerleave={() => (isPointedAt = false)}
      onfocusin={() => (hasFocus = true)}
      onfocusout={() => (hasFocus = false)}
    >
      <span>{message.text}</span>
      {#if message.action}<button type="button" onclick={message.action.run}>{message.action.label}</button>{/if}
    </div>
  {/if}
</div>

<style>
  /* Over the chat list, where most chats are archived, and clear of the message box. */
  .place {
    position: fixed;
    z-index: 5;
    bottom: 16px;
    left: 16px;

    /* Above the box at the foot of a chat. */
    @media (width < 720px) {
      bottom: 104px;
      right: 16px;
      display: grid;
      justify-content: center;
      pointer-events: none;
    }
  }

  .message {
    padding: 4px 4px 4px 14px;
    border-radius: var(--radius-medium);
    background: var(--primary);
    box-shadow: var(--shadow-large);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(13.5px * var(--text-scale));
    color: var(--on-primary);
    white-space: nowrap;
    pointer-events: auto;
    animation: land 160ms var(--ease);

    &:not(:has(button)) {
      padding: 10px 14px;
    }
  }

  button {
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-tiny);
    font-weight: 600;

    &:hover {
      background: color-mix(in oklab, currentColor 14%, transparent);
    }

    &:focus-visible {
      outline-color: currentColor;
      outline-offset: -2px;
    }

    @media (width < 720px) {
      height: 44px;
      padding: 0 14px;
    }
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
