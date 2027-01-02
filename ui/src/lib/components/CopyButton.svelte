<script lang="ts">
  import Button from "./Button.svelte";

  /** Copies a text, and says for a moment whether that worked. A plain button stands out from what is under it. */
  let { text, label, variant = "quiet", isSmall = true }: { text: string | (() => Promise<string>); label?: string; variant?: "plain" | "quiet"; isSmall?: boolean } = $props();

  const outcomeTime = 1_500;
  let outcome = $state<"Copied" | "Not copied" | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => () => clearTimeout(timer));

  async function copy(): Promise<void> {
    clearTimeout(timer);
    try {
      await navigator.clipboard.writeText(typeof text === "string" ? text : await text());
      outcome = "Copied";
    } catch {
      // The browser can refuse, and has no clipboard at all on an address that is not secure.
      outcome = "Not copied";
    }
    timer = setTimeout(() => (outcome = null), outcomeTime);
  }
</script>

<Button {variant} {isSmall} aria-label={label} onclick={copy}><span aria-live="polite">{outcome ?? "Copy"}</span></Button>
