<script lang="ts">
  import { untrack } from "svelte";
  import Button from "$lib/components/Button.svelte";
  import Segments from "$lib/components/Segments.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import ServerImageField from "./ServerImageField.svelte";
  import { toServer, type ServerDraft } from "./serverDraft";
  import ValueFields from "./ValueFields.svelte";

  interface Props {
    start: ServerDraft;
    isNew: boolean;
    close: () => void;
  }

  let { start, isNew, close }: Props = $props();

  const draft = $state(untrack(() => start));
  let problem = $state<string | null>(null);
  let isBusy = $state(false);
  let isRemoving = $state(false);

  /** Closes the form when it works. */
  async function run(action: () => Promise<void>): Promise<void> {
    isBusy = true;
    problem = null;
    try {
      await action();
      close();
    } catch (error) {
      const text = describeProblem(error);
      problem = `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
    } finally {
      isBusy = false;
    }
  }

  function save(event: SubmitEvent): void {
    event.preventDefault();
    const server = toServer($state.snapshot(draft));
    if (server) void run(() => helper.actions.saveServer(server));
    else problem = "A quote in the command isn't closed.";
  }
</script>

<form aria-label={isNew ? "New server" : `Edit ${start.name}`} onsubmit={save}>
  {#if !isNew && helper.offers("serverImages")}<ServerImageField server={start.name} />{/if}
  <div class="pair">
    <label
      >Name<input
        class="field"
        autocomplete="off"
        spellcheck="false"
        bind:value={draft.name}
        {@attach field => {
          if (isNew) field.focus();
        }}
      /></label
    >
    <Segments
      label="Kind"
      options={[
        { value: "http", name: "Address" },
        { value: "command", name: "Command" },
      ]}
      value={draft.kind}
      onpick={kind => (draft.kind = kind)}
    />
  </div>
  {#if draft.kind === "http"}
    <label>Address<input class="field mono" inputmode="url" autocomplete="off" spellcheck="false" placeholder="https://" bind:value={draft.address} /></label>
    <ValueFields title="Headers" noun="Header" bind:values={draft.headers} />
  {:else}
    <label>Command<input class="field mono" autocomplete="off" spellcheck="false" bind:value={draft.command} /></label>
    <ValueFields title="Variables" noun="Variable" bind:values={draft.variables} />
  {/if}
  {#if problem}<p role="alert">{problem}</p>{/if}
  <footer>
    {#if isRemoving}
      <span>Remove {start.name}?</span>
      <Button onclick={() => (isRemoving = false)}>Keep</Button>
      <Button variant="primary" disabled={isBusy} onclick={() => run(() => helper.actions.removeServer(start.id))}>Remove</Button>
    {:else}
      {#if !isNew}<div class="first"><Button variant="quiet" onclick={() => (isRemoving = true)}>Remove</Button></div>{/if}
      <Button onclick={close}>Cancel</Button>
      <Button variant="primary" type="submit" disabled={isBusy}>Save</Button>
    {/if}
  </footer>
</form>

<style>
  form {
    margin: 8px 0 16px;
    padding: 16px;
    border-radius: var(--radius-large);
    background: var(--background-subtle);
    border: 1px solid var(--border);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;

    & :global(.field) {
      width: 100%;
      height: 32px;
      padding: 0 10px;
      border: 1px solid var(--border-strong);
      border-radius: var(--radius-small);
      background: var(--background);
      font-size: calc(13px * var(--text-scale));
      font-weight: 400;
      color: var(--text);

      @media (width < 720px) {
        height: 44px;
        font-size: calc(16px * var(--text-scale));
      }
    }

    & > label,
    & .pair > label,
    & :global(legend) {
      padding: 0;
      font-size: calc(13px * var(--text-scale));
      font-weight: 500;
    }

    & > label,
    & .pair > label {
      display: grid;
      gap: 6px;
    }

    & :global(legend) {
      margin-bottom: 6px;
    }
  }

  .mono {
    font-family: var(--mono);
    letter-spacing: 0;
  }

  .pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: end;
    gap: 16px;

    @media (width < 720px) {
      grid-template-columns: minmax(0, 1fr);
      justify-items: start;

      & > label {
        width: 100%;
      }
    }
  }

  p {
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }

  footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
  }

  .first {
    margin-right: auto;
  }
</style>
