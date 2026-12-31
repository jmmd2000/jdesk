<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import TurnStatus from "$lib/chat/TurnStatus.svelte";
  import type { Agent } from "$lib/messages/rows";
  import { themeChoice } from "$lib/theme.svelte";
  import { agentEffect } from "./agentEffect";
  import { loadingChoice, type LoadingStyle } from "./loadingChoice.svelte";
  import { endRun, quietTime, startRun } from "./loadingRun";
  import { readColour, readMark, readWords } from "./measure";
  import { messageShapes } from "./messageShapes";
  import { dotSize, Picture } from "./picture";
  import { sandEffect } from "./sandEffect";
  import type { LoadingEffect, MarkDot, Place, Reveal, Scene } from "./scene";
  import { tideEffect } from "./tideEffect";

  interface Props {
    /** The chat's ID, or that of a session that is not a chat yet. */
    id: string;
    agent: Agent;
    /** The part that the messages come into. It is hidden until they arrive. */
    content?: HTMLElement;
    /** The messages are in the content. */
    isReady?: boolean;
    onend?: () => void;
  }

  let { id, agent, content, isReady = false, onend }: Props = $props();

  const effects: Record<LoadingStyle, LoadingEffect> = { agent: agentEffect, tide: tideEffect, sand: sandEffect };
  /** A wait of this length gets a line that says so. */
  const longWait = 4_000;
  const widestColumn = 800;
  /** The moment that is drawn for somebody who wants no motion. */
  const stillMoment = 2_000;

  // A new chat gets a new component.
  // svelte-ignore state_referenced_locally
  const run = startRun(id, performance.now(), () => loadingChoice.next());
  const style = effects[run.style];
  const isStill = new MediaQuery("prefers-reduced-motion: reduce");

  let stage: HTMLElement;
  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);
  let mark = $state.raw<MarkDot[]>([]);
  let isLong = $state(false);
  let arrivedAt: number | null = null;
  let words: Place[] = [];

  const longSince = Date.now() - (performance.now() - run.startedAt);

  $effect(() => {
    void themeChoice.isDark;
    void readMark(agent, readColour(stage, "--text")).then(dots => (mark = dots));
  });

  $effect(() => {
    const timer = setTimeout(() => (isLong = true), run.startedAt + longWait - performance.now());
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (!content) return;
    const shown = content;
    shown.style.opacity = "0";
    return () => {
      shown.style.removeProperty("opacity");
      shown.style.removeProperty("clip-path");
    };
  });

  $effect(() => {
    if (width === 0 || height === 0) return;
    void themeChoice.isDark;
    const scene = makeScene();
    if (!scene) return;
    let frame = 0;
    const next = (now: number) => {
      if (drawFrame(scene, now)) return end();
      frame = requestAnimationFrame(next);
    };
    if (drawFrame(scene, performance.now())) return end();
    frame = requestAnimationFrame(next);
    return () => cancelAnimationFrame(frame);
  });

  function end(): void {
    endRun(id);
    onend?.();
  }

  function makeScene(): Scene | null {
    canvas.width = Math.ceil(width / dotSize);
    canvas.height = Math.ceil(height / dotSize);
    const context = canvas.getContext("2d");
    if (!context) return null;
    const padding = parseFloat(getComputedStyle(stage).paddingLeft);
    const column = Math.min(width - padding * 2, content?.clientWidth ?? widestColumn);
    const area = { width: canvas.width, height: canvas.height, left: Math.round((width - column) / 2 / dotSize), columnWidth: Math.round(column / dotSize) };
    return {
      picture: new Picture(canvas, context),
      shapes: messageShapes(run.seed, area),
      mark,
      words,
      colours: { text: readColour(stage, "--dots-text"), bubble: readColour(stage, "--dots-bubble"), words: readColour(stage, "--text-tertiary") },
      hue: readColour(stage, `--agent-${agent}`),
    };
  }

  /** Returns true once the messages are all there. */
  function drawFrame(scene: Scene, now: number): boolean {
    const waited = now - run.startedAt;
    if (isReady && arrivedAt === null) {
      if (waited < quietTime || isStill.current) return true;
      arrivedAt = now;
      words = content ? readWords(stage, content) : [];
      scene.words = words;
    }
    if (waited < quietTime) return false;
    const arrived = arrivedAt === null ? null : now - arrivedAt;
    if (arrived !== null && arrived > style.length) return true;
    scene.picture.clear();
    const reveal = style.draw(scene, { shown: isStill.current ? stillMoment : waited - quietTime, arrived });
    scene.picture.show();
    showContent(reveal);
    return false;
  }

  function showContent({ opacity, top }: Reveal): void {
    if (!content) return;
    content.style.opacity = String(opacity);
    if (top === undefined) return;
    const hidden = stage.getBoundingClientRect().top + top * dotSize - content.getBoundingClientRect().top;
    content.style.clipPath = `inset(${Math.max(0, hidden)}px 0 0)`;
  }
</script>

<div class="stage" aria-busy={!isReady} bind:this={stage} bind:clientWidth={width} bind:clientHeight={height}>
  <canvas bind:this={canvas} style:width="{Math.ceil(width / dotSize) * dotSize}px" style:height="{Math.ceil(height / dotSize) * dotSize}px" aria-hidden="true"></canvas>
  {#if isLong && !isReady}<div class="long" role="status"><TurnStatus label="Reading a long chat" startedAt={longSince} /></div>{/if}
</div>

<style>
  .stage {
    position: absolute;
    inset: 0;
    overflow: hidden;
    padding: 0 24px;
    pointer-events: none;

    @media (width < 720px) {
      padding: 0 16px;
    }
  }

  canvas {
    position: absolute;
    inset: 0;
    image-rendering: pixelated;
  }

  .long {
    position: absolute;
    inset: auto 24px 8px;
    max-width: var(--chat-width);
    margin: 0 auto;

    @media (width < 720px) {
      inset-inline: 16px;
    }
  }
</style>
