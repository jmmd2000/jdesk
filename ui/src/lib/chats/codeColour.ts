import DOMPurify from "dompurify";

const languages = new Set(["bash", "c", "cpp", "csharp", "css", "diff", "go", "java", "javascript", "json", "python", "rust", "sql", "typescript", "xml", "yaml"]);

const aliases = new Map([
  ["sh", "bash"],
  ["shell", "bash"],
  ["zsh", "bash"],
  ["cs", "csharp"],
  ["c++", "cpp"],
  ["golang", "go"],
  ["html", "xml"],
  ["svg", "xml"],
  ["js", "javascript"],
  ["jsx", "javascript"],
  ["py", "python"],
  ["rs", "rust"],
  ["ts", "typescript"],
  ["tsx", "typescript"],
  ["yml", "yaml"],
]);

export function codeLanguage(info: string | undefined): string | undefined {
  const name = info?.trim().toLowerCase().split(/\s+/)[0] ?? "";
  const language = aliases.get(name) ?? name;
  return languages.has(language) ? language : undefined;
}

const coloured = new WeakSet<HTMLElement>();
let highlighter: ReturnType<typeof loadHighlighter> | undefined;

function loadHighlighter() {
  return import("./codeHighlighter").then(module => module.codeHighlighter);
}

/** Colours the text of an already escaped code element. Only classed spans may go back into the page. */
export async function colourCode(element: HTMLElement): Promise<void> {
  const language = element.getAttribute("data-code-language");
  if (!language || !languages.has(language) || coloured.has(element)) return;
  coloured.add(element);
  try {
    const highlight = await (highlighter ??= loadHighlighter());
    if (!element.isConnected && element.parentElement === null) return;
    const source = element.textContent;
    const fragment = DOMPurify.sanitize(highlight.highlight(source, { language }).value, {
      ALLOWED_TAGS: ["span"],
      ALLOWED_ATTR: ["class"],
      ALLOW_DATA_ATTR: false,
      ALLOW_ARIA_ATTR: false,
      RETURN_DOM_FRAGMENT: true,
    });
    if (fragment?.textContent === source) element.replaceChildren(fragment);
  } catch {
    // The escaped text is already in place if the optional colours fail to load.
  }
}
