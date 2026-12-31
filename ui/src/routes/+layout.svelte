<script lang="ts">
  import "@fontsource-variable/inter/wght.css";
  import "@fontsource-variable/inter/wght-italic.css";
  import "@fontsource-variable/geist-mono/wght.css";
  import "$lib/styles/tokens.css";
  import "$lib/styles/base.css";

  let { children } = $props();
</script>

{@render children()}
