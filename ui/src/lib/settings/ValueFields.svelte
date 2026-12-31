<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { emptyValue, type DraftValue } from "./serverDraft";

  /** The headers of an address or the variables of a command. `noun` is what one of them is called. */
  let { values = $bindable(), title, noun }: { values: DraftValue[]; title: string; noun: string } = $props();
</script>

<fieldset>
  <legend>{title}</legend>
  {#each values as value, index (value)}
    <div class="value">
      <input class="field" aria-label="{noun} name" placeholder="Name" autocomplete="off" spellcheck="false" bind:value={value.name} />
      <input
        class="field"
        aria-label="{noun} value"
        type={value.isSecret ? "password" : "text"}
        placeholder={value.isStored ? "Set" : "Value"}
        autocomplete="off"
        spellcheck="false"
        data-1p-ignore
        data-bwignore
        bind:value={value.text}
      />
      <label><input type="checkbox" bind:checked={value.isSecret} />Secret</label>
      <Button variant="quiet" isSquare aria-label="Remove {value.name || noun.toLowerCase()}" onclick={() => (values = values.filter((_, place) => place !== index))}><Icon name="close" /></Button>
    </div>
  {/each}
  <Button onclick={() => (values = [...values, emptyValue()])}><Icon name="plus" />Add {noun.toLowerCase()}</Button>
</fieldset>

<style>
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .value {
    margin-bottom: 8px;
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr) auto auto;
    align-items: center;
    gap: 8px;

    @media (width < 720px) {
      margin-bottom: 16px;
      grid-template-columns: minmax(0, 1fr) auto;

      & > .field {
        grid-column: 1 / -1;
      }
    }
  }

  label {
    min-height: 32px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: calc(13px * var(--text-scale));

    & input {
      width: 16px;
      height: 16px;
      margin: 0;
      accent-color: var(--primary);
    }
  }
</style>
