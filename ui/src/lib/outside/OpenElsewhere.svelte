<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";

  interface Props {
    chatID: string;
    isBusy: boolean;
    retry: () => void;
    copy: () => void;
    /** Closes the other program, by the name that the helper gave it. */
    takeOver: (holder: string) => void;
  }

  /** Stands over the message box while a message can't go out, because two programs in one session lose each other's turns. */
  let { chatID, isBusy, retry, copy, takeOver }: Props = $props();

  /** The other program can end its turn, or start one, while the notice stands. */
  const lookEvery = 5_000;

  let holder = $state<string | null>(null);
  /** Until the first look is done no button takes a press, because another one can still come beside it. */
  let hasLooked = $state(false);
  const isDisabled = $derived(isBusy || !hasLooked);

  async function look(id: string): Promise<void> {
    // The notice still has its other ways on.
    holder = await helper.actions.findHolder(id).catch(() => null);
    hasLooked = true;
  }

  $effect(() => {
    if (isBusy) return;
    void look(chatID);
    const timer = setInterval(() => void look(chatID), lookEvery);
    return () => clearInterval(timer);
  });
</script>

<div>
  <Notice title="Open in another program">
    {#snippet footer()}
      <Button disabled={isDisabled} onclick={copy}>Continue in a copy</Button>
      <Button variant={holder === null ? "primary" : undefined} disabled={isDisabled} onclick={retry}>Try again</Button>
      {#if holder !== null}
        {@const found = holder}
        <Button variant="primary" disabled={isDisabled} onclick={() => takeOver(found)}>Use it here</Button>
      {/if}
    {/snippet}
  </Notice>
</div>

<style>
  div {
    margin-bottom: 8px;
  }
</style>
