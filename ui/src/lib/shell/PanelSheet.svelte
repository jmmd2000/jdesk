<script lang="ts">
  import { afterNavigate } from "$app/navigation";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PanelView from "./PanelView.svelte";
  import { loadChatContent } from "./chatContent.svelte";
  import { columnPanels, panelTitles, showPanel, type PanelID } from "./layout";
  import { panelLayout } from "./panelLayout.svelte";

  /** A phone's way to the panels: a button, and a screen with all of them in one column. */
  let isOpen = $state(false);
  let sheet: HTMLDialogElement;

  const panels = $derived(columnPanels(panelLayout.current));
  /** The chat list has a screen of its own on a phone, also when it is hidden elsewhere. */
  const hidden = $derived(panelLayout.offered.filter(panel => panel !== "chats" && !panelLayout.isShown(panel)));

  function open(): void {
    isOpen = true;
    sheet.showModal();
  }

  function show(panel: PanelID): void {
    panelLayout.ask(panel);
    void panelLayout.move(panel, layout => showPanel(layout, panel));
  }

  $effect(() => {
    if (isOpen) loadChatContent();
  });

  // A link in a panel leads to the screen underneath.
  afterNavigate(() => sheet.close());
</script>

<Button aria-haspopup="dialog" onclick={open}><Icon name="rightDock" />Panels</Button>

<dialog aria-label="Panels" bind:this={sheet} onclose={() => (isOpen = false)}>
  {#if isOpen}
    <header>
      <h2>Panels</h2>
      <Button variant="quiet" isSquare aria-label="Close" onclick={() => sheet.close()}><Icon name="close" /></Button>
    </header>
    <div class="column">
      {#each panels as panel (panel)}<PanelView {panel} />{/each}
      {#if hidden.length > 0}
        <section aria-label="Hidden panels">
          <h3>Hidden</h3>
          {#each hidden as panel (panel)}
            <div class="hidden">
              {panelTitles[panel]}
              <Button data-show={panel} aria-label="Show {panelTitles[panel]}" onclick={() => show(panel)}>Show</Button>
            </div>
          {/each}
        </section>
      {/if}
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: 100%;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: var(--background-subtle);
    color: var(--text);

    &[open] {
      display: flex;
      flex-direction: column;
    }
  }

  header {
    flex: none;
    height: 56px;
    padding: 0 2px 0 16px;
    border-bottom: 1px solid var(--border);
    background: var(--background);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2 {
    font-size: calc(16px * var(--text-scale));
    font-weight: 600;
    letter-spacing: -0.012em;
  }

  .column {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;

    & > :global(section:first-child) {
      border-top: 0;
    }
  }

  section {
    padding: 12px 16px 16px;
    border-top: 1px solid var(--border);
  }

  h3 {
    height: 44px;
    display: flex;
    align-items: center;
    font-size: calc(16px * var(--text-scale));
    font-weight: 600;
    letter-spacing: -0.012em;
  }

  .hidden {
    height: 52px;
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
</style>
