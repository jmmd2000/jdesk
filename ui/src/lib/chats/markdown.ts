import DOMPurify, { type Config } from "dompurify";
import { Marked } from "marked";

const allowedTags = [
  ...["p", "br", "hr", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "ul", "ol", "li", "pre", "code"],
  ...["strong", "em", "del", "a", "table", "thead", "tbody", "tr", "th", "td"],
];

const cleaning: Config = {
  ALLOWED_TAGS: allowedTags,
  ALLOWED_ATTR: ["href", "start"],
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

function drawMarkdown(source: string): string {
  const template = document.createElement("template");
  template.innerHTML = DOMPurify.sanitize(markdown.parse(source, { async: false }), cleaning);
  checkLinks(template.content);
  return template.innerHTML;
}

/** Draws an agent's Markdown as HTML that is safe to put in the page. Text that can't be drawn, such as when it is nested too deep, is shown as it is. */
export function renderMarkdown(source: string): string {
  try {
    return drawMarkdown(source);
  } catch {
    return `<p>${escapeHTML(source).replaceAll("\n", "<br>")}</p>`;
  }
}
