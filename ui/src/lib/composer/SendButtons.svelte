<script lang="ts" module>
  export interface StopAction {
    isStopping: boolean;
    isDisabled: boolean;
    run: () => void;
  }
</script>

<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { PressGuard } from "./pressGuard.svelte";

  interface Props {
    /** Null when nothing runs. */
    stop: StopAction | null;
    /** There is nothing to send. */
    isEmpty: boolean;
    canSend: boolean;
    send: () => void;
  }

  /**
   * The main button is Stop while a turn runs and there is nothing to send. Otherwise it is Send, with a quiet Stop beside it. The main button
   * changes under the pointer then, so for a moment after a change neither takes a press.
   */
  let { stop, isEmpty, canSend, send }: Props = $props();

  const guard = new PressGuard();
  const isMainStop = $derived(stop !== null && isEmpty);
  const stopLabel = $derived(stop?.isStopping ? "Stopping" : "Stop");

  const isRunning = $derived(stop !== null);

  // The quiet Stop also moves what is beside it.
  $effect(() => {
    void isMainStop;
    void isRunning;
    guard.restart();
    return () => guard.stop();
  });

  /** A key that is held down would press the button again after the pause. */
  function ignoreHeldKey(event: KeyboardEvent): void {
    if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
  }

  function press(event: MouseEvent, action: () => void): void {
    if (guard.allowsClick(event)) action();
  }
</script>

<div role="presentation" onpointerdown={() => guard.startPress()} onkeydown={ignoreHeldKey}>
  {#if stop && !isMainStop}
    <Button variant="quiet" isSquare aria-label={stopLabel} disabled={stop.isDisabled} aria-disabled={!guard.isReady} onclick={event => press(event, stop.run)}><Icon name="stop" /></Button>
  {/if}
  <!-- One element for both, so the focus stays on it. -->
  <Button
    variant="primary"
    isSquare
    aria-label={isMainStop ? stopLabel : "Send"}
    disabled={isMainStop ? stop?.isDisabled : !canSend}
    aria-disabled={!guard.isReady}
    onclick={event => press(event, isMainStop && stop ? stop.run : send)}><Icon name={isMainStop ? "stop" : "up"} /></Button
  >
</div>

<style>
  div {
    display: flex;
    gap: 8px;

    /* The wait is too short to show. */
    & > :global(button[aria-disabled="true"]:enabled) {
      opacity: 1;
    }
  }
</style>
