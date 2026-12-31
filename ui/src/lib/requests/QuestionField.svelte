<script lang="ts">
  import type { FieldValue, FormField } from "$lib/chats/questionForm";

  let { field, value = $bindable(), problem }: { field: FormField; value: FieldValue; problem: string | null } = $props();

  const id = $props.id();
  const inputType = $derived(field.type === "text" && field.format === "date" ? "date" : "text");

  function setChosen(option: string, isChosen: boolean): void {
    if (!Array.isArray(value)) return;
    value = isChosen ? [...value, option] : value.filter(other => other !== option);
  }
</script>

{#snippet details()}
  {#if field.description}<small id="{id}-description">{field.description}</small>{/if}
  {#if problem}<small class="problem" id="{id}-problem" role="alert">{problem}</small>{/if}
{/snippet}

{#if field.type === "choice" || field.type === "choices"}
  <fieldset aria-describedby="{id}-description {id}-problem">
    <legend>{field.label}</legend>
    <div class="options">
      {#each field.options as option, index (index)}
        <label class="option">
          {#if field.type === "choice"}
            <input type="radio" name={id} value={option.value} bind:group={value} />
          {:else}
            <input type="checkbox" checked={Array.isArray(value) && value.includes(option.value)} onchange={event => setChosen(option.value, event.currentTarget.checked)} />
          {/if}
          <span
            >{option.label}{#if option.description}<small>{option.description}</small>{/if}</span
          >
        </label>
      {/each}
    </div>
    {@render details()}
  </fieldset>
{:else if field.type === "yesOrNo"}
  <div>
    <label class="option">
      <input type="checkbox" checked={value === true} onchange={event => (value = event.currentTarget.checked)} />
      <span>{field.label}</span>
    </label>
    {@render details()}
  </div>
{:else}
  <div>
    <label class="name" for={id}>{field.label}</label>
    <input
      {id}
      type={inputType}
      inputmode={field.type === "number" ? "decimal" : undefined}
      autocomplete="off"
      aria-invalid={problem !== null}
      aria-describedby="{id}-description {id}-problem"
      bind:value
    />
    {@render details()}
  </div>
{/if}

<style>
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend,
  .name {
    display: block;
    margin-bottom: 6px;
    padding: 0;
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  .options {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;

    @media (width < 720px) {
      display: grid;
    }
  }

  .option {
    min-height: 34px;
    padding: 6px 12px 6px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    display: flex;
    align-items: flex-start;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
    cursor: pointer;
    transition: border-color 120ms var(--ease);

    &:hover {
      border-color: var(--text-tertiary);
    }

    &:has(:checked) {
      border-color: var(--ask-colour);
      box-shadow: 0 0 0 3px var(--ask-ring);
    }

    &:has(:focus-visible) {
      outline: 2px solid var(--ask-colour);
      outline-offset: 2px;
    }

    & span {
      min-width: 0;
      overflow-wrap: anywhere;
    }

    & input {
      flex: none;
      width: 14px;
      height: 14px;
      margin: 3px 0 0;
      outline: none;
      accent-color: var(--ask-colour);
    }

    @media (width < 720px) {
      min-height: 44px;
      padding-block: 10px;
      font-size: calc(14px * var(--text-scale));
    }
  }

  div > input {
    width: 100%;
    height: 34px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-small);
    background: var(--background);
    font-size: calc(13px * var(--text-scale));

    &:focus-visible {
      outline: none;
      border-color: var(--ask-colour);
      box-shadow: 0 0 0 3px var(--ask-ring);
    }

    @media (width < 720px) {
      height: 44px;
      font-size: calc(16px * var(--text-scale));
    }
  }

  small {
    display: block;
    font-size: calc(12.5px * var(--text-scale));
    font-weight: 400;
    color: var(--text-tertiary);

    fieldset > &,
    div > & {
      margin-top: 6px;
    }
  }

  .problem {
    font-weight: 500;
    color: var(--text);
  }
</style>
