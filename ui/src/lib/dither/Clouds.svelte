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

  $effect(() => {
    if (width === 0 || height === 0) return;
    canvas.width = Math.ceil(width / dotSize);
    canvas.height = Math.ceil(height / dotSize);
    const sky = new Sky(canvas.width, canvas.height);
    const context = canvas.getContext("2d");
    if (!context) return;
    const picture = context.createImageData(canvas.width, canvas.height);

    const draw = (milliseconds: number) => {
      sky.draw(picture, milliseconds / 1000);
      context.globalCompositeOperation = "copy";
      context.putImageData(picture, 0, 0);
      // The dots take the theme's colour.
      context.globalCompositeOperation = "source-in";
      context.fillStyle = getComputedStyle(canvas).color;
      context.fillRect(0, 0, canvas.width, canvas.height);
    };

    if (isStill.current) return draw(0);
    // A new size empties the canvas, so it is filled again at once.
    draw(performance.now());
    let frame = 0;
    let drawnAt = 0;
    const next = (now: number) => {
      frame = requestAnimationFrame(next);
      if (now - drawnAt < frameGap) return;
      drawnAt = now;
      draw(now);
    };
    frame = requestAnimationFrame(next);
    return () => cancelAnimationFrame(frame);
  });
</script>

<div bind:clientWidth={width} bind:clientHeight={height}>
  <canvas bind:this={canvas} style:width="{Math.ceil(width / dotSize) * dotSize}px" style:height="{Math.ceil(height / dotSize) * dotSize}px" aria-hidden="true"></canvas>
</div>

<style>
  div {
    height: 100%;
    overflow: hidden;
  }

  canvas {
    display: block;
    color: var(--dots);
    image-rendering: pixelated;
    pointer-events: none;
  }
</style>
