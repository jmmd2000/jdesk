<script lang="ts">
  import { askingSubagent } from "$lib/chats/approvals";
  import { agentNames } from "$lib/chats/labels";
  import { checkAnswer, readForm, type FieldValue } from "$lib/chats/questionForm";
  import { answerText } from "$lib/chats/questions";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow, QuestionRow } from "$lib/messages/rows";
  import AnsweredLine from "./AnsweredLine.svelte";
  import { AnswerGuard } from "./answerGuard.svelte";
  import { Answering } from "./answering.svelte";
  import QuestionField from "./QuestionField.svelte";
  import RequestCard from "./RequestCard.svelte";

  let { question, chat, isOnDesk }: { question: QuestionRow; chat: ChatRow; isOnDesk: boolean } = $props();

  /** A child's request shows in its parent too. */
  const asker = $derived(helper.rows.findChat(question.chat_id) ?? chat);
  const agent = $derived(helper.rows.askingAgent(question));
  const subagent = $derived(askingSubagent(question, agent ? agentNames[agent] : "the agent", asker.id === chat.id ? undefined : asker));
  const formID = $props.id();
  // A card belongs to one request for as long as it exists.
  // svelte-ignore state_referenced_locally
  const answering = new Answering(question.id);
  const guard = new AnswerGuard();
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

  function stopEarlyClick(event: MouseEvent): void {
    if (!guard.allowsClick(event)) event.preventDefault();
  }

  function decline(event: MouseEvent): void {
    if (!guard.allowsClick(event)) return;
    void answering.send(() => helper.actions.answerQuestion(question.id, { action: "decline" }));
  }
</script>

{#if question.answered_at === null}
  <div {@attach guard.watch}>
    <RequestCard {chat} {agent} sentence={question.message} askedAt={question.asked_at} {isOnDesk} problem={answering.problem}>
      {#if subagent}<p class="asker">Asked by {subagent}</p>{/if}
      {#if fields}
        <form id={formID} novalidate onsubmit={submit}>
          {#each fields as field, index (field.key)}
            <QuestionField {field} bind:value={values[index]} problem={problems[index] ?? null} />
          {/each}
        </form>
      {:else}
        <p>This request can't be shown</p>
      {/if}
      {#snippet footer()}
        <Button disabled={answering.isSending} aria-disabled={!guard.isReady} onclick={decline}>Decline</Button>
        {#if fields}<Button variant="primary" type="submit" form={formID} disabled={answering.isSending} aria-disabled={!guard.isReady} onclick={stopEarlyClick}>Answer</Button>{/if}
      {/snippet}
    </RequestCard>
  </div>
{:else}
  {@const answer = answerText(question)}
  <AnsweredLine icon="question" text={question.message} isCode={false} outcome={answer.label} isRefused={!answer.isAccepted} isLate={answering.isLate} />
{/if}

<style>
  /* On the Desk the card is as high as its row. */
  div {
    display: grid;
  }

  form {
    display: grid;
    gap: 14px;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  .asker {
    margin-bottom: 12px;
  }
</style>
