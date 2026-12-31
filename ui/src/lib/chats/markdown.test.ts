// @vitest-environment jsdom
import { describe, expect, test } from "vitest";
import { renderMarkdown } from "./markdown";

function draw(source: string): HTMLElement {
  const holder = document.createElement("div");
  holder.innerHTML = renderMarkdown(source);
  return holder;
}

describe("renderMarkdown", () => {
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
