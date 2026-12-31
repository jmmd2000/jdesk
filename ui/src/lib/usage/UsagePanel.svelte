<script lang="ts">
  import { agentNames, chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import { panelLayout } from "$lib/shell/panelLayout.svelte";
  import ChatUsage from "./ChatUsage.svelte";
  import Meter from "./Meter.svelte";
  import { listPlans, oldestReport, vendorPages } from "./plans";
  import { usageFigures } from "./usageFigures.svelte";

  const chat = $derived(openChat.row);
  const chatID = $derived(chat?.id ?? null);
  const quota = $derived(usageFigures.usage?.quota ?? []);
  const plans = $derived(listPlans(quota, clock.minute));
  const reportedAt = $derived(oldestReport(quota));
  const children = $derived(chat ? helper.rows.childChats(chat.id) : []);
  const chatUsage = $derived(chat && usageFigures.chatID === chat.id ? usageFigures.usage?.chat : null);

  /** The agents report their figures as a turn runs and when it ends, in any chat. */
  const busyChats = $derived(
    helper.rows
      .listChats()
      .filter(row => row.state !== "idle")
      .map(row => `${row.id} ${row.state}`)
      .join()
  );

  // What is used outside jdesk is only known by asking, so it asks again each minute while someone can see it.
  $effect(() => {
    void busyChats;
    void clock.minute;
    const isInView = !panelLayout.isFolded("usage") && document.visibilityState === "visible";
    if (helper.plansVersion > 0 && isInView) void usageFigures.load(chatID);
  });
</script>

<Panel panel="usage" note={reportedAt === null ? undefined : `Updated ${formatWhen(reportedAt, clock.minute)}`}>
  <div class="container">
    {#if usageFigures.problem}<p role="alert">{usageFigures.problem}</p>{/if}
    <div class="parts">
      {#if chat && chatUsage}<div class="chat">
          <ChatUsage title={chatTitle(chat)} usage={chatUsage} childAgents={[...new Set(children.map(child => child.agent))].filter(agent => agent !== null).toSorted()} />
        </div>{/if}
      <div class="plans">
        {#each plans as plan (plan.agent)}
          <section aria-label={agentNames[plan.agent]}>
            <h3>
              <AgentMark agent={plan.agent} />{agentNames[plan.agent]}
              <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the address is outside the app -->
              <a href={vendorPages[plan.agent].address} target="_blank" rel="noreferrer" title={vendorPages[plan.agent].label} aria-label={vendorPages[plan.agent].label}
                ><Icon name="outside" size={14} /></a
              >
            </h3>
            {#each plan.lines as line (line.key)}
              <Meter
                label={line.label}
                percent={line.percent}
                isFull={line.isUsedUp}
                isNear={line.isNear}
                detail={line.ending}
                mark={line.passed === null ? null : { percent: line.passed, label: `${line.passed}% of the time has passed` }}
              />
            {/each}
          </section>
        {:else}
          {#if usageFigures.usage}<p>No plan figures yet</p>{/if}
        {/each}
      </div>
    </div>
  </div>
</Panel>

<style>
  /* The panel can be narrow in a side dock and wide in the bottom one, so its parts follow its own width. */
  .container {
    padding: 4px 8px 16px;
    container: panel / inline-size;
  }

  .parts,
  .plans {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 28px;
  }

  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }

  h3 {
    height: 24px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;

    @media (width < 720px) {
      height: 44px;
      font-size: 14px;
    }
  }

  a {
    margin-left: auto;
    padding: 4px;
    border-radius: var(--radius-tiny);
    display: grid;
    color: var(--text-tertiary);

    &:hover {
      background: var(--fill);
      color: var(--text);
    }

    @media (width < 720px) {
      padding: 14px;
    }
  }

  p {
    font-size: 13px;
    color: var(--text-tertiary);
  }

  /* Wide and low, as in the bottom dock: the chat is beside the plans. */
  @container panel (width >= 760px) {
    .parts {
      grid-template-columns: minmax(0, 1fr) minmax(0, 2fr);
      column-gap: 48px;
    }

    .plans {
      grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    }
  }
</style>
