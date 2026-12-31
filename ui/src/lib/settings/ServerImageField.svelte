<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import { uploadContent } from "$lib/data/content";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import { serverImages } from "$lib/mcp/serverImages.svelte";
  import ServerMark from "$lib/mcp/ServerMark.svelte";
  import { BadImageError, squareImage } from "./serverImage";

  /** The image belongs to this name, so it is saved at once and apart from the rest of the server. */
  let { server }: { server: string } = $props();

  let fileField: HTMLInputElement;
  let problem = $state<string | null>(null);
  let isBusy = $state(false);

  async function run(action: () => Promise<void>): Promise<void> {
    isBusy = true;
    problem = null;
    try {
      await action();
    } catch (error) {
      problem = error instanceof BadImageError ? `${error.message}.` : `Not saved. ${describeProblem(error)}.`;
    } finally {
      isBusy = false;
    }
  }

  function keepPicked(): void {
    const file = fileField.files?.[0];
    if (!file) return;
    void run(async () => {
      const hash = await uploadContent(await squareImage(file));
      await helper.actions.setServerImage(server, hash);
    });
    // The same file can then be picked again.
    fileField.value = "";
  }
</script>

<div class="image" role="group" aria-label="Image of {server}">
  <ServerMark {server} size={72} />
  <div class="buttons">
    <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden bind:this={fileField} onchange={keepPicked} />
    <Button disabled={isBusy} onclick={() => fileField.click()}>Choose image</Button>
    {#if serverImages.of(server)}
      <Button disabled={isBusy} onclick={() => run(() => helper.actions.setServerImage(server, null))}>Use the mark</Button>
    {/if}
  </div>
</div>
{#if problem}<p role="alert">{problem}</p>{/if}

<style>
  .image {
    display: flex;
    align-items: center;
    gap: 18px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }
</style>
