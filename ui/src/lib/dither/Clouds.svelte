<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import { Sky } from "./clouds";

  /** The width of a dot, in CSS pixels. */
  const dotSize = 3;
  /** A dither looks the same at a low rate, and the PC stays quiet. */
  const frameGap = 1000 / 24;

  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);
  const isStill = new MediaQuery("prefers-reduced-motion: reduce");

  let sky: Sky | null = null;
  let lastPointer: { x: number; y: number } | null = null;

  /** The clouds are behind the page, so the pointer is followed on the whole window. */
  function handlePointer(event: PointerEvent): void {
    if (isStill.current) return;
    const box = canvas.getBoundingClientRect();
    const pointer = { x: (event.clientX - box.left) / dotSize, y: (event.clientY - box.top) / dotSize };
    if (lastPointer) sky?.stir(lastPointer, pointer);
    lastPointer = pointer;
  }

  /** The way back in starts somewhere else. */
  function forgetPointer(): void {
    lastPointer = null;
  }

  $effect(() => {
    if (width === 0 || height === 0) return;
    canvas.width = Math.ceil(width / dotSize);
    canvas.height = Math.ceil(height / dotSize);
    const drawnSky = new Sky(canvas.width, canvas.height);
    sky = drawnSky;
    const context = canvas.getContext("2d");
    if (!context) return;
    const picture = context.createImageData(canvas.width, canvas.height);

    const draw = (milliseconds: number) => {
      drawnSky.draw(picture, milliseconds / 1000);
      context.globalCompositeOperation = "copy";
      context.putImageData(picture, 0, 0);
      // The dots take the theme's colour.
      context.globalCompositeOperation = "source-in";
      context.fillStyle = getComputedStyle(canvas).color;
      context.fillRect(0, 0, canvas.width, canvas.height);
    };

    if (isStill.current) return draw(0);
    let frame = 0;
    let drawnAt = 0;
    const next = (now: number) => {
      frame = requestAnimationFrame(next);
      if (now - drawnAt < frameGap) return;
      drawnSky.settle(Math.min(now - drawnAt, 100) / 1000);
      drawnAt = now;
      draw(now);
    };
    frame = requestAnimationFrame(next);
    return () => cancelAnimationFrame(frame);
  });
</script>

<svelte:window onpointermove={handlePointer} />
<svelte:body onpointerleave={forgetPointer} />

<div bind:clientWidth={width} bind:clientHeight={height}><canvas bind:this={canvas} aria-hidden="true"></canvas></div>

<style>
  div {
    height: 100%;
    overflow: hidden;
  }

  canvas {
    display: block;
    width: 100%;
    height: 100%;
    color: var(--dots);
    image-rendering: pixelated;
    pointer-events: none;
  }
</style>
