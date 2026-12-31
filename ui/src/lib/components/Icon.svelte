<script lang="ts" module>
  const paths = {
    plus: "M8 3.5v9M3.5 8h9",
    search: "M11.25 7a4.25 4.25 0 1 1-8.5 0 4.25 4.25 0 0 1 8.5 0ZM13 13l-2.8-2.8",
    right: "m6 4 4 4-4 4",
    left: "m10 4-4 4 4 4",
    up: "M8 12.5v-9M4 7.5l4-4 4 4",
    arrowDown: "M8 3.5v9M4 8.5l4 4 4-4",
    arrowLeft: "M12.5 8h-9M7.5 4l-4 4 4 4",
    arrowRight: "M3.5 8h9M8.5 4l4 4-4 4",
    grip: "M6 4h.01M10 4h.01M6 8h.01M10 8h.01M6 12h.01M10 12h.01",
    outside: "M9.5 2.5h4v4M13.5 2.5 8 8M11.5 9v3a1.5 1.5 0 0 1-1.5 1.5H4A1.5 1.5 0 0 1 2.5 12V6A1.5 1.5 0 0 1 4 4.5h3",
    archive: "M3 3h10a.5.5 0 0 1 .5.5v2a.5.5 0 0 1-.5.5H3a.5.5 0 0 1-.5-.5v-2A.5.5 0 0 1 3 3ZM3.5 6v5.5A1.5 1.5 0 0 0 5 13h6a1.5 1.5 0 0 0 1.5-1.5V6M6.5 8.5h3",
    restore: "M3 8a5 5 0 1 0 1.5-3.5L3 6M3 3v3h3",
    trash: "M3 4.5h10M6.5 4.5v-2h3v2M4.5 4.5l.5 9h6l.5-9M7 7v4M9 7v4",
    more: "M4 8h.01M8 8h.01M12 8h.01",
    list: "M2.5 4.5 3.5 5.5 5.5 3M2.5 11l1 1 2-2.5M8 4.5h5.5M8 11h5.5",
    refresh: "M13 8a5 5 0 1 1-1.5-3.5L13 6M13 3v3h-3",
    hide: "M2.5 8s2-4 5.5-4 5.5 4 5.5 4-2 4-5.5 4-5.5-4-5.5-4ZM3 13 13 3",
    stop: "M5 4h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1Z",
    down: "m4 6 4 4 4-4",
    check: "m3.5 8.5 3 3 6-7",
    terminal: "m3.5 5 3 3-3 3M8.5 11h4",
    clip: "M13 7.5 8 12.5a3 3 0 0 1-4.3-4.2l5.2-5.2a2 2 0 0 1 2.8 2.8L6.6 11a1 1 0 0 1-1.4-1.4L9.7 5",
    file: "M9.5 2h-5A1.5 1.5 0 0 0 3 3.5v9A1.5 1.5 0 0 0 4.5 14h7a1.5 1.5 0 0 0 1.5-1.5v-7zM9.5 2v3.5H13",
    branch: "M4 3v5.5A2.5 2.5 0 0 0 6.5 11H12M9.5 8.5 12 11l-2.5 2.5",
    close: "m4.5 4.5 7 7M11.5 4.5l-7 7",
    question: "M6 6a2 2 0 1 1 3 1.7c-.6.4-1 .8-1 1.6M8 12v.1M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0Z",
    person: "M8 7.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM3 13.5c0-2.5 2.2-4 5-4s5 1.5 5 4",
    plug: "M6 2.5v3M10 2.5v3M4 5.5h8v2a4 4 0 0 1-8 0zM8 11.5v2.5",
    star: "m8 2.5 1.7 3.5 3.8.5-2.8 2.7.7 3.8L8 11.2 4.6 13l.7-3.8L2.5 6.5 6.3 6z",
    folder: "M2.5 4.5A1.5 1.5 0 0 1 4 3h2.5L8 4.5h4A1.5 1.5 0 0 1 13.5 6v5.5A1.5 1.5 0 0 1 12 13H4a1.5 1.5 0 0 1-1.5-1.5z",
    picture: "M4 3h8a1.5 1.5 0 0 1 1.5 1.5v7A1.5 1.5 0 0 1 12 13H4a1.5 1.5 0 0 1-1.5-1.5v-7A1.5 1.5 0 0 1 4 3ZM3 11.5l3-3 2.5 2.5 2-2 2.8 2.8M10 6h.01",
    pen: "M10.5 3 13 5.5l-7 7-3 .5.5-3z",
    collapse: "m5 2.5 3 3 3-3M5 13.5l3-3 3 3M2.5 8h11",
    expand: "m5 5 3-3 3 3M5 11l3 3 3-3M2.5 8h11",
    sliders: "M2.5 5h6M12.5 5h1M2.5 11h1M7.5 11h6M12.5 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0ZM7.5 11a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z",
    desk: "M3.5 2.5H6a1 1 0 0 1 1 1V6a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1ZM10 2.5h2.5a1 1 0 0 1 1 1V6a1 1 0 0 1-1 1H10a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1ZM3.5 9H6a1 1 0 0 1 1 1v2.5a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1ZM10 9h2.5a1 1 0 0 1 1 1v2.5a1 1 0 0 1-1 1H10a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1Z",
    leftDock: "M4 3h8a1.5 1.5 0 0 1 1.5 1.5v7A1.5 1.5 0 0 1 12 13H4a1.5 1.5 0 0 1-1.5-1.5v-7A1.5 1.5 0 0 1 4 3ZM6.5 3v10",
    rightDock: "M4 3h8a1.5 1.5 0 0 1 1.5 1.5v7A1.5 1.5 0 0 1 12 13H4a1.5 1.5 0 0 1-1.5-1.5v-7A1.5 1.5 0 0 1 4 3ZM9.5 3v10",
    bottomDock: "M4 3h8a1.5 1.5 0 0 1 1.5 1.5v7A1.5 1.5 0 0 1 12 13H4a1.5 1.5 0 0 1-1.5-1.5v-7A1.5 1.5 0 0 1 4 3ZM2.5 9.5h11",
  };

  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg viewBox="0 0 16 16" width={size} height={size} aria-hidden="true" class={name}><path d={paths[name]} /></svg>

<style>
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .stop {
    fill: currentColor;
  }

  /* Their dots are lines with no length, as wide as the stroke. */
  .grip,
  .more {
    stroke-width: 2;
  }
</style>
