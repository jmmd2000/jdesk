<script lang="ts">
  import { onDestroy } from "svelte";
  import { chatTitle } from "$lib/chats/labels";
  import { draftFor } from "$lib/composer/drafts.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { Answers, ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import { writeMessage, type AnswersMessage } from "./answers";
  import AnswersBar from "./AnswersBar.svelte";
  import AnswersView from "./AnswersView.svelte";
  import { KeptAnswers } from "./keptAnswers.svelte";
  import PageFrame from "./PageFrame.svelte";

  /** A page that an agent made, and the way for what the user fills in on it to its chat. An artefact gets a component of its own. */
  let { artefact, version, inGallery = false }: { artefact: ArtefactRow; version: ArtefactVersionRow; inGallery?: boolean } = $props();

  const kept = new KeptAnswers(() => artefact);
  // svelte-ignore state_referenced_locally
  const draft = draftFor(`answers ${artefact.id}`);
  /** What the page in the frame has said. Another page has to say its own first, so kept answers never go out as those of another version. */
  let posted = $state.raw<Answers | null>(null);
  /** The message on show. It stays as it is while the page changes its answers. */
  let viewed = $state.raw<AnswersMessage | null>(null);

  const chat = $derived(helper.rows.findChat(artefact.chat_id));
  const newest = $derived(posted && writeMessage(artefact.path, version.position, posted));
  const frameKey = $derived(`${version.content_hash} ${artefact.scripts_allowed}`);

  $effect.pre(() => {
    void frameKey;
    posted = null;
  });

  onDestroy(() => void kept.save());

  function take(answers: Answers): void {
    posted = answers;
    kept.keep(answers);
  }

  function finish(message: AnswersMessage): void {
    void kept.markSent(message.answers);
    if (viewed === message) viewed = null;
  }
</script>

<div>
  {#key frameKey}<PageFrame {artefact} {version} findAnswers={() => kept.last} onanswers={take} />{/key}
</div>
{#if chat && posted}
  <AnswersBar answers={posted} sent={kept.sent} hasFailedToSave={kept.hasFailed} isArchived={chat.archived_at !== null} onview={() => (viewed = newest)} />
{/if}
{#if chat && viewed}
  <AnswersView
    {chat}
    {draft}
    sendLabel={inGallery ? `Send to ${chatTitle(chat)}` : undefined}
    message={viewed}
    isOld={newest !== null && newest.text !== viewed.text}
    onupdate={() => (viewed = newest)}
    onsent={finish}
    onclose={() => (viewed = null)}
  />
{/if}

<style>
  div {
    flex: 1;
    min-height: 0;
  }
</style>
