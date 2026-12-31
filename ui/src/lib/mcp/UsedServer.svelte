<script lang="ts">
  import type { ChatServer } from "$lib/messages/replies";
  import { serverColour } from "./serverMark";
  import ServerMark from "./ServerMark.svelte";
  import { stateLabels } from "./stateLabels";
  import { describeBar, describeCalls, type TurnBar } from "./turnBars";

  interface Props {
    server: ChatServer;
    calls: number;
    bars: TurnBar[];
    /** The number of calls that fills the height. */
    mostCalls: number;
  }

  let { server, calls, bars, mostCalls }: Props = $props();

  const lowest = 6;
  const highest = 22;

  function barHeight(barCalls: number): number {
    return lowest + ((highest - lowest) * barCalls) / mostCalls;
  }
</script>

<div class="server">
  <ServerMark server={server.name} size={28} />
  <b>{server.name}</b>
  {#if server.state}<span class="state">{stateLabels[server.state]}</span>{/if}
  <span class="calls">{describeCalls(calls)}</span>
</div>
<ol aria-label="Calls of {server.name} by turn" style:--colour={serverColour(server.name)}>
  {#each bars as bar (bar.first)}
    {#if bar.calls > 0}
      <li class="hasCalls" title={describeBar(bar)}><span>{describeBar(bar)}</span><i style:height="{barHeight(bar.calls)}px"></i></li>
    {:else}
      <li aria-hidden="true" title={describeBar(bar)}><i></i></li>
    {/if}
  {/each}
</ol>
<dl>
  {#each server.tools as tool (tool.name)}
    <div>
      <dt title={tool.name}>{tool.name}</dt>
      <dd>{tool.calls}</dd>
    </div>
  {/each}
</dl>

<style>
  .server {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: calc(13px * var(--text-scale));
  }

  b {
    min-width: 0;
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  .state {
    flex: none;
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    color: var(--warning);
  }

  .calls {
    flex: none;
    margin-left: auto;
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  ol {
    height: 22px;
    margin: 8px 0 6px;
    display: flex;
  }

  li {
    position: relative;
    flex: 1;
    /* A chat with few turns has no bar as wide as the panel. */
    max-width: 28px;
    display: flex;
    align-items: flex-end;

    /* The gap belongs to the bar, so the pointer is always on one. */
    & > i {
      flex: 1;
      height: 2px;
      margin-right: 2px;
      border-radius: 1px;
      background: var(--border-strong);
    }

    &.hasCalls > i {
      background: var(--colour);
    }

    /* Only for a screen reader. */
    & > span {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }

  dl {
    margin: 0;
    font-size: calc(12px * var(--text-scale));
    line-height: calc(20px * var(--text-scale));
    color: var(--text-secondary);

    & > div {
      display: flex;
      justify-content: space-between;
      gap: 12px;
      font-family: var(--mono);
      letter-spacing: 0;
    }
  }

  dt {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  dd {
    flex: none;
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
</style>
