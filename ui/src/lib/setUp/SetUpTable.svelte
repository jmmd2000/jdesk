<script lang="ts" module>
  /** What one agent has of a row. With no text it is only marked as there. */
  export interface SetUpCell {
    isMissing: boolean;
    text?: string;
    detail?: string;
  }
</script>

<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { agentNames } from "$lib/chats/labels";
  import Icon from "$lib/components/Icon.svelte";
  import type { Agent } from "$lib/messages/rows";

  /** One row for each thing and one column for each agent. */
  let { label, agents, rows }: { label: string; agents: Agent[]; rows: { name: string; cells: SetUpCell[] }[] } = $props();
</script>

<table aria-label={label}>
  <thead>
    <tr>
      <th class="name">{label}</th>
      {#each agents as agent (agent)}<th>{agentNames[agent]}</th>{/each}
    </tr>
  </thead>
  <tbody>
    {#each rows as { name, cells } (name)}
      <tr>
        <th scope="row" class="name">{showUnseen(name)}</th>
        {#each cells as { isMissing, text, detail }, index (agents[index])}
          <td>
            {#if isMissing}
              <span class="missing"><i></i>Missing</span>
            {:else if text}
              <!-- A path breaks after a slash. -->
              {#each showUnseen(text).split(/(?<=\/)/) as part, place (place)}{part}<wbr />{/each}
            {:else}
              <span class="there" role="img" aria-label="Yes"><Icon name="check" /></span>
            {/if}
            {#if detail}<small>{detail}</small>{/if}
          </td>
        {/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    border-spacing: 0;
    background: var(--background);
    table-layout: fixed;
    overflow: hidden;
    font-size: calc(13px * var(--text-scale));
    text-align: left;
  }

  th,
  td {
    padding: 9px 8px;
    vertical-align: top;
    overflow-wrap: anywhere;

    &:first-child {
      padding-left: 14px;
    }

    &:last-child {
      padding-right: 14px;
    }
  }

  thead th {
    padding-block: 7px;
    background: var(--background-subtle);
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    color: var(--text-tertiary);
  }

  tbody > tr > * {
    border-top: 1px solid var(--border);
  }

  tbody th {
    font-weight: 500;
  }

  td {
    color: var(--text-secondary);
  }

  .name {
    width: 31%;
  }

  .missing {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 500;
    color: var(--text);
  }

  i {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--warning);
  }

  .there {
    height: 20px;
    display: flex;
    align-items: center;
    color: var(--text-tertiary);
  }

  small {
    display: block;
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);
  }

  @media (width < 720px) {
    th,
    td {
      padding-inline: 5px;

      &:first-child {
        padding-left: 12px;
      }

      &:last-child {
        padding-right: 8px;
      }
    }

    .name {
      width: 27%;
    }

    .missing {
      gap: 5px;
    }
  }
</style>
