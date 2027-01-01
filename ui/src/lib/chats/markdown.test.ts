// @vitest-environment jsdom
import fc from "fast-check";
import { describe, expect, test, vi } from "vitest";
import { colourCode, type ColourRequest, type ColourResult } from "./codeColour";
import { codeHighlighter } from "./codeHighlighter";
import { MarkdownText } from "./markdown";

const renderMarkdown = (source: string) => new MarkdownText().draw(source);

function draw(source: string): HTMLElement {
  const holder = document.createElement("div");
  holder.innerHTML = renderMarkdown(source)
    .map(part => (part.type === "html" ? part.html : ""))
    .join("");
  return holder;
}

describe("a drawn text", () => {
  test.each([
    ["a script tag", "Hello <script>alert(1)</script>"],
    ["a script tag on its own line", "Hello\n\n<script>alert(1)</script>"],
    ["an onerror attribute", '<img src="x" onerror="alert(1)">'],
    ["a javascript: link", "[open](javascript:alert(1))"],
    ["a javascript: link in capitals with a tab", "[open](<JAVA\tSCRIPT:alert(1)>)"],
    ["a javascript: link written with entities", "[open](&#106;avascript:alert(1))"],
    ["an iframe", '<iframe src="https://example.com"></iframe>'],
    ["a data URL image", "![chart](data:image/svg+xml;base64,PHN2Zy8+)"],
    ["an image from another address", "![chart](https://example.com/seen.png)"],
    ["a style attribute", '<p style="position:fixed">over everything</p>'],
    ["HTML hidden in a code fence's language", '```"><img src=x onerror=alert(1)>\ncode\n```'],
  ])("%s does nothing", (_name, source) => {
    const drawn = draw(source);
    const attributes = [...drawn.querySelectorAll("*")].flatMap(element => element.getAttributeNames());
    expect(drawn.querySelectorAll("script, img, iframe, style, svg, a")).toHaveLength(0);
    expect(attributes).toEqual([]);
  });

  test("a reply that can't be drawn is shown as plain text", () => {
    const source = `${">".repeat(20_000)} <b>deep</b>\nend`;
    const drawn = draw(source);
    expect(drawn.textContent).toBe(source.replace("\n", ""));
    expect(drawn.querySelectorAll("b, blockquote")).toHaveLength(0);
  });

  test("HTML in a reply is shown as text", () => {
    expect(draw("Use <b>bold</b> here").textContent.trim()).toBe("Use <b>bold</b> here");
  });

  test.each([
    ["file:///etc/passwd", false],
    ["/settings", false],
    ["#top", false],
    ["mailto:someone@example.com", false],
    ["http://example.com/", true],
    ["https://example.com/", true],
  ])("a link to %s opens: %s", (address, opens) => {
    const link = draw(`[label](${address})`).querySelector("a");
    expect(link?.getAttribute("href") === address).toBe(opens);
    expect(draw(`[label](${address})`).textContent.trim()).toBe("label");
  });
});

test("a text that grows is drawn as the whole of it would be", () => {
  const piece = fc.constantFrom(
    ...["Words ", "**bold** ", "\n", "\n\n", "- item\n", "1. first\n", "# Title\n", "```\n", "```mermaid\npie\n```\n", "> quote\n", "| a | b |\n", "|---|---|\n", "    "],
    ...["[Guide][1] ", "[1]: https://example.com/guide\n", "[1]: https://example.com/other\n", "<b>", "`code` ", "---\n"]
  );
  fc.assert(
    fc.property(fc.array(piece, { maxLength: 25 }), pieces => {
      const growing = new MarkdownText();
      let text = "";
      for (const next of pieces) {
        text += next;
        expect(growing.draw(text)).toEqual(renderMarkdown(text));
      }
    })
  );
});

describe("the parts of a text", () => {
  const types = (source: string) => renderMarkdown(source).map(part => part.type);

  test("a diagram and a document are parts of their own, with the text around them", () => {
    const parts = renderMarkdown("Before\n\n```mermaid\npie\n```\n\nBetween\n\n````md\n# Plan\n\n```js\n1\n```\n````");
    expect(parts.map(part => (part.type === "html" ? part.html.trim() : [part.type, part.source]))).toEqual([
      "<p>Before</p>",
      ["diagram", "pie"],
      "<p>Between</p>",
      ["document", "# Plan\n\n```js\n1\n```"],
    ]);
  });

  test("a block that still arrives, or is in another language, stays code", () => {
    expect(types("```mermaid\nflowchart LR\n  A --> B")).toEqual(["html"]);
    expect(types("````md\n```js\n1\n```")).toEqual(["html"]);
    expect(types("```js\n1\n```")).toEqual(["html"]);
  });

  test("a link in one part finds its address in another", () => {
    const [first] = renderMarkdown("[Guide][1]\n\n```mermaid\npie\n```\n\n[1]: https://example.com/guide");
    expect(first).toMatchObject({ html: expect.stringContaining('href="https://example.com/guide"') as string });
  });
});

test("only a closed, known fence is coloured, and its HTML stays text", async () => {
  const source = 'const tag = "<img src=x onerror=alert(1)>"; // <script>';
  const drawn = draw(`~~~TS\n${source}\n~~~\n\n\`\`\`unknown\n${source}\n\`\`\`\n\n\`\`\`js\n${source}`);
  const blocks = [...drawn.querySelectorAll<HTMLElement>("pre code")];
  class FakeWorker {
    onmessage: ((event: MessageEvent<ColourResult>) => void) | null = null;

    postMessage({ id, source, language }: ColourRequest): void {
      const markup = codeHighlighter.highlight(source, { language }).value;
      queueMicrotask(() => this.onmessage?.(new MessageEvent("message", { data: { id, markup } })));
    }
  }

  vi.stubGlobal("Worker", FakeWorker);
  try {
    await Promise.all(blocks.map(colourCode));
  } finally {
    vi.unstubAllGlobals();
  }
  expect(blocks.map(block => block.textContent?.trimEnd())).toEqual([source, source, source]);
  expect(blocks[0].querySelector(".hljs-keyword")?.textContent).toBe("const");
  expect(blocks.slice(1).every(block => !block.firstElementChild)).toBe(true);
  for (const element of blocks[0].querySelectorAll("*")) {
    expect(element.tagName).toBe("SPAN");
    expect(element.getAttributeNames()).toEqual(["class"]);
  }
});
