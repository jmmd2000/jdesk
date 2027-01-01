import DOMPurify, { type Config } from "dompurify";
import { Marked, type Token, type Tokens } from "marked";
import { codeLanguage } from "./codeColour";

const allowedTags = [
  ...["p", "br", "hr", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "ul", "ol", "li", "pre", "code"],
  ...["strong", "em", "del", "a", "table", "thead", "tbody", "tr", "th", "td"],
];

const cleaning: Config = {
  ALLOWED_TAGS: allowedTags,
  ALLOWED_ATTR: ["href", "start", "data-code-language"],
  ALLOW_DATA_ATTR: false,
  ALLOW_ARIA_ATTR: false,
};

function escapeHTML(text: string): string {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}

const markdown = new Marked({
  gfm: true,
  breaks: true,
  renderer: {
    // HTML in a reply is shown as the text it is. It is never part of the page.
    html: ({ text }) => escapeHTML(text),
    // A picture from another address would tell that address that the reply was read.
    image: ({ text }) => escapeHTML(text),
    code: token => {
      const language = isClosed(token) ? codeLanguage(token.lang) : undefined;
      const attribute = language ? ` data-code-language="${language}"` : "";
      return `<pre><code${attribute}>${escapeHTML(token.text.replace(/\n$/, ""))}\n</code></pre>\n`;
    },
    checkbox: ({ checked }) => (checked ? "☑ " : "☐ "),
  },
});

function isWebAddress(address: string): boolean {
  return URL.canParse(address) && ["http:", "https:"].includes(new URL(address).protocol);
}

/** A link that doesn't lead to the web becomes plain text. */
function checkLinks(fragment: DocumentFragment): void {
  for (const link of fragment.querySelectorAll("a")) {
    if (isWebAddress(link.getAttribute("href") ?? "")) {
      link.target = "_blank";
      link.rel = "noopener noreferrer";
    } else {
      link.replaceWith(...link.childNodes);
    }
  }
}

/** The button that copies a code block stands in this element, because the block itself scrolls sideways. */
function wrapCodeBlocks(fragment: DocumentFragment): void {
  for (const block of fragment.querySelectorAll("pre")) {
    const wrapper = document.createElement("div");
    block.replaceWith(wrapper);
    wrapper.append(block);
  }
}

function drawToken(token: Token): string {
  const template = document.createElement("template");
  template.innerHTML = DOMPurify.sanitize(markdown.parser([token]), cleaning);
  checkLinks(template.content);
  wrapCodeBlocks(template.content);
  return template.innerHTML;
}

/** A piece of an agent's text: a block as HTML that is safe to put in the page, the source of a Mermaid diagram, or a Markdown document of its own. */
export type MarkdownPart = { type: "html"; html: string } | { type: "diagram" | "document"; source: string };

const drawnLanguages: Record<string, "diagram" | "document"> = { mermaid: "diagram", markdown: "document", md: "document" };

/** Whether the last line of a code block is its closing fence. The one of a reply that still arrives is missing. */
function isClosed({ raw }: Tokens.Code): boolean {
  const fence = /^ {0,3}(`{3,}|~{3,})/.exec(raw)?.[1];
  const lines = raw.trimEnd().split("\n");
  const last = lines[lines.length - 1].trim();
  return fence !== undefined && lines.length > 1 && last.startsWith(fence) && last.replaceAll(fence[0], "") === "";
}

function readPart(token: Token): Exclude<MarkdownPart, { type: "html" }> | null {
  if (token.type !== "code") return null;
  const code = token as Tokens.Code;
  const type = drawnLanguages[code.lang?.trim().toLowerCase() ?? ""];
  return type && isClosed(code) ? { type, source: code.text } : null;
}

/**
 * Draws one text of an agent, block by block. A reply grows a few letters at a time, and only its last block is another one then, so the
 * others are taken from the last time.
 */
export class MarkdownText {
  /** The HTML of each block of the last time, by all that marked read in it. */
  private blocks = new Map<string, string>();

  /** Text that can't be drawn, such as when it is nested too deep, is shown as it is. */
  draw(source: string): MarkdownPart[] {
    try {
      return this.split(source);
    } catch {
      return [{ type: "html", html: `<p>${escapeHTML(source).replaceAll("\n", "<br>")}</p>` }];
    }
  }

  private split(source: string): MarkdownPart[] {
    const blocks = new Map<string, string>();
    const parts: MarkdownPart[] = [];
    for (const token of markdown.lexer(source)) {
      if (token.type === "space" || token.type === "def") continue;
      const part = readPart(token);
      if (part) {
        parts.push(part);
        continue;
      }
      const key = JSON.stringify(token);
      const html = this.blocks.get(key) ?? drawToken(token);
      blocks.set(key, html);
      parts.push({ type: "html", html });
    }
    this.blocks = blocks;
    return parts;
  }
}
