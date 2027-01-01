import type { ColourRequest, ColourResult } from "./codeColour";
import { codeHighlighter } from "./codeHighlighter";

globalThis.addEventListener("message", ({ data }: MessageEvent<ColourRequest>) => {
  const { id, language, source } = data;
  let markup: string | null = null;
  try {
    markup = codeHighlighter.highlight(source, { language }).value;
  } catch {
    // The block keeps its escaped text when a grammar cannot colour it.
  }
  globalThis.postMessage({ id, markup } satisfies ColourResult);
});
