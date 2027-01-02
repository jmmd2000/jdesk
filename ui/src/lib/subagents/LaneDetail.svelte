<script lang="ts">
  import type { Lane } from "$lib/chats/lanes";
  import ChildEntries from "./ChildEntries.svelte";
  import LaneBody from "./LaneBody.svelte";

  /** What a lane holds when it is open. `wantedCallID` is the call that a link led to. */
  let { lane, wantedCallID }: { lane: Lane; wantedCallID?: string } = $props();
</script>

{#if lane.type === "child"}
  <ChildEntries chat={lane.chat} />
{:else}
  <LaneBody work={lane.work} note={lane.subagent.kind ?? undefined} {wantedCallID} />
{/if}
