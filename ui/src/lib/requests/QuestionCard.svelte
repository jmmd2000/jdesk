<script lang="ts">
  import { checkAnswer, readForm, type FieldValue } from "$lib/chats/questionForm";
  import { answerText } from "$lib/chats/questions";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow, QuestionRow } from "$lib/messages/rows";
  import AnsweredLine from "./AnsweredLine.svelte";
  import { Answering } from "./answering.svelte";
  import QuestionField from "./QuestionField.svelte";
  import RequestCard from "./RequestCard.svelte";

  let { question, chat, isOnDesk = false }: { question: QuestionRow; chat: ChatRow; isOnDesk?: boolean } = $props();

  const formID = $props.id();
  // A card belongs to one request for as long as it exists.
  // svelte-ignore state_referenced_locally
  const answering = new Answering(question.id);
  // The form of a question never changes.
  // svelte-ignore state_referenced_locally
  const fields = readForm(question.options);
  const values: FieldValue[] = $state((fields ?? []).map(field => field.initial));
  let problems: (string | null)[] = $state([]);

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    const checked = checkAnswer(fields ?? [], $state.snapshot(values));
    problems = checked.isValid ? [] : checked.problems;
    if (checked.isValid) void answering.send(() => helper.actions.answerQuestion(question.id, { action: "accept", content: checked.content }));
  }

  function decline(): void {
    void answering.send(() => helper.actions.answerQuestion(question.id, { action: "decline" }));
  }
</script>

{#if question.answered_at === null}
  <RequestCard {chat} sentence={question.message} askedAt={question.asked_at} {isOnDesk} problem={answering.problem}>
    {#if fields}
      <form id={formID} novalidate onsubmit={submit}>
        {#each fields as field, index (field.key)}
          <QuestionField {field} bind:value={values[index]} problem={problems[index] ?? null} />
        {/each}
      </form>
    {:else}
      <p>jdesk can't show this form.</p>
    {/if}
    {#snippet footer()}
      <Button disabled={answering.isSending} onclick={decline}>Decline</Button>
      {#if fields}<Button variant="primary" type="submit" form={formID} disabled={answering.isSending}>Answer</Button>{/if}
    {/snippet}
  </RequestCard>
{:else}
  {@const answer = answerText(question)}
  <AnsweredLine icon="question" text={question.message} isCode={false} outcome={answer.label} isRefused={!answer.isAccepted} isLate={answering.isLate} />
{/if}

<style>
  form {
    display: grid;
    gap: 14px;
  }

  p {
    font-size: 13px;
    color: var(--text-secondary);
  }
</style>
