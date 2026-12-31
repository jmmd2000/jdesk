<script lang="ts">
  import StatusLine from "$lib/components/StatusLine.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";

  /** Keeps a chat in step with its session while it is on screen, because another program can add to that. */
  let { chatID }: { chatID: string } = $props();

  let problem = $state<string | null>(null);
  let visibility = $state<DocumentVisibilityState>("visible");

  $effect(() => {
    if (helper.readyConnection === 0 || visibility === "hidden") return;
    void follow(chatID);
    return () => void follow(null);
  });

  async function follow(followedID: string | null): Promise<void> {
    try {
      await helper.actions.followOutside(followedID);
      problem = null;
    } catch (error) {
      // After a lost connection the chat is followed again.
      if (helper.status === "ready" && followedID !== null) problem = `${describeProblem(error)}.`;
    }
  }
</script>

<svelte:document bind:visibilityState={visibility} />

{#if problem}<StatusLine title="New messages won't show.">{problem}</StatusLine>{/if}
