<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    detail?: string;
    problem: string | null;
    /** Cards that belong over the box. */
    above?: Snippet;
    action: Snippet;
  }

  /** What stands in the place of a chat's message box while the chat takes no messages, with the way to change that. */
  let { title, detail, problem, above, action }: Props = $props();
</script>

<div class="place">
  <div class="column">
    {@render above?.()}
    {#if problem}<p role="alert">{problem}</p>{/if}
    <section aria-label={title}>
      <p><b>{title}</b> {detail}</p>
      {@render action()}
    </section>
  </div>
</div>

<style>
  .place {
    flex: none;
    padding: 12px 24px 20px;

    @media (width < 720px) {
      padding: 12px 16px 16px;
    }
  }

  .column {
    max-width: var(--chat-width);
    margin: 0 auto;
  }

  section {
    padding: 10px 10px 10px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background-subtle);
    display: flex;
    align-items: center;
    gap: 12px;

    & p {
      flex: 1;
      min-width: 0;
    }
  }

  p {
    font-size: 13px;
    color: var(--text-secondary);

    &[role="alert"] {
      margin-bottom: 8px;
      padding: 0 14px;
    }

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  b {
    font-weight: 500;
    color: var(--text);
  }
</style>
