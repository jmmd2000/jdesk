<script lang="ts">
  import { agentNames, chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import { helper } from "$lib/helper.svelte";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import ChatUsage from "./ChatUsage.svelte";
  import Meter from "./Meter.svelte";
  import { listPlans, oldestReport, vendorPages } from "./plans";
  import { usageFigures } from "./usageFigures.svelte";

  const chat = $derived(openChat.row);
  const chatID = $derived(chat?.id ?? null);
  const quota = $derived(usageFigures.usage?.quota ?? []);
  const plans = $derived(listPlans(quota, clock.minute));
  const reportedAt = $derived(oldestReport(quota));
  const chatUsage = $derived(chat && usageFigures.chatID === chat.id ? usageFigures.usage?.chat : null);

  /** The agents report their figures as a turn runs and when it ends, in any chat. */
  const busyChats = $derived(
    helper.rows
      .listChats()
      .filter(row => row.state !== "idle")
      .map(row => `${row.id} ${row.state}`)
      .join()
  );

  $effect(() => {
    void busyChats;
    if (helper.readyConnection > 0) void usageFigures.load(chatID);
  });
</script>

<Panel panel="usage" note={reportedAt === null ? undefined : `Updated ${formatWhen(reportedAt, clock.minute)}`}>
  <div class="container">
    {#if usageFigures.problem}<p role="alert">{usageFigures.problem}</p>{/if}
    <div class="parts">
      <div class="plans">
        {#each plans as plan (plan.agent)}
          <section aria-label={agentNames[plan.agent]}>
            <h3>
              <AgentMark agent={plan.agent} />{agentNames[plan.agent]}
              <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the address is outside the app -->
              <a href={vendorPages[plan.agent].address} target="_blank" rel="noreferrer">{vendorPages[plan.agent].label}</a>
            </h3>
            {#each plan.lines as line (line.key)}
              <Meter label={line.label} percent={line.percent} isFull={line.isUsedUp} isNear={line.isNear} detail={line.ending} />
            {/each}
          </section>
        {:else}
          {#if usageFigures.usage}<p>No plan figures yet</p>{/if}
        {/each}
      </div>
      {#if chat && chatUsage}<div class="chat"><ChatUsage title={chatTitle(chat)} usage={chatUsage} /></div>{/if}
    </div>
  </div>
</Panel>

<style>
  /* The panel can be narrow in a side dock and wide in the bottom one, so its parts follow its own width. */
  .container {
    padding: 0 8px 4px;
    container: panel / inline-size;
  }

  section + section,
  .chat {
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
  }

  h3 {
    height: 32px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;

    @media (width < 720px) {
      height: 44px;
      font-size: 14px;
    }
  }

  a {
    margin-left: auto;
    font-size: 12px;
    font-weight: 400;
    color: var(--text-secondary);
    text-underline-offset: 2px;

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      padding: 12px 0;
      font-size: 13px;
    }
  }

  p {
    padding-bottom: 8px;
    font-size: 13px;
    color: var(--text-tertiary);
  }

  /* Wide and low, as in the bottom dock: the chat is beside the plans. */
  @container panel (width >= 760px) {
    .parts {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      column-gap: 48px;
    }

    .chat {
      margin-top: 0;
      padding-top: 0;
      border-top: 0;
    }
  }
</style>
