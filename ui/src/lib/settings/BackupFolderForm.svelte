<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";

  /** `folder` is empty for the one inside the data folder. `saved` gets the folder from before, when it is another one. */
  let { folder, close, saved }: { folder: string; close: () => void; saved: (oldFolder: string | null) => void } = $props();

  // The form starts with the folder of the moment it was opened.
  // svelte-ignore state_referenced_locally
  let text = $state(folder);
  let isBusy = $state(false);
  let problem = $state<string | null>(null);

  async function save(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    isBusy = true;
    problem = null;
    try {
      saved(await helper.actions.setBackupFolder(text.trim() || null));
    } catch (error) {
      problem = `${describeProblem(error)}.`;
    } finally {
      isBusy = false;
    }
  }
</script>

<form onsubmit={save}>
  <label>Folder<input autocomplete="off" spellcheck="false" placeholder="Inside the data folder" bind:value={text} /></label>
  {#if problem}<p role="alert">{problem}</p>{/if}
  <footer>
    <Button onclick={close}>Cancel</Button>
    <Button variant="primary" type="submit" disabled={isBusy}>{isBusy ? "Checking" : "Save"}</Button>
  </footer>
</form>

<style>
  form {
    padding: 8px 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }

  label {
    display: grid;
    gap: 6px;
    font-size: calc(13.5px * var(--text-scale));

    @media (width < 720px) {
      font-size: calc(15px * var(--text-scale));
    }
  }

  input {
    width: 100%;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-small);
    background: var(--background);
    font: 400 calc(13px * var(--text-scale)) var(--mono);
    letter-spacing: 0;
    color: var(--text);

    @media (width < 720px) {
      height: 44px;
      font-size: calc(16px * var(--text-scale));
    }
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }
</style>
