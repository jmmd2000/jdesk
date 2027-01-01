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

export interface ColourRequest {
  id: number;
  language: string;
  source: string;
}

export interface ColourResult {
  id: number;
  markup: string | null;
}

const coloured = new WeakSet<HTMLElement>();
const pending = new Map<number, (markup: string | null) => void>();
let worker: Worker | undefined;
let nextID = 0;

function startWorker(): Worker {
  const highlighter = new Worker(new URL("./codeWorker.ts", import.meta.url), { type: "module" });
  highlighter.onmessage = ({ data }: MessageEvent<ColourResult>) => {
    const receive = pending.get(data.id);
    pending.delete(data.id);
    receive?.(data.markup);
  };
  const stop = () => {
    if (worker !== highlighter) return;
    highlighter.terminate();
    worker = undefined;
    for (const receive of pending.values()) receive(null);
    pending.clear();
  };
  highlighter.onerror = stop;
  highlighter.onmessageerror = stop;
  return highlighter;
}

function requestColour(source: string, language: string): Promise<string | null> {
  const highlighter = (worker ??= startWorker());
  const id = nextID++;
  return new Promise(resolve => {
    highlighter.postMessage({ id, source, language } satisfies ColourRequest);
    pending.set(id, resolve);
  });
}

/** Colours the text of an already escaped code element. Only classed spans may go back into the page. */
export async function colourCode(element: HTMLElement): Promise<void> {
  const language = element.getAttribute("data-code-language");
  if (!language || !languages.has(language) || coloured.has(element)) return;
  coloured.add(element);
  try {
    const source = element.textContent;
    const markup = await requestColour(source, language);
    if (markup === null || element.parentElement === null || element.textContent !== source) return;
    const fragment = DOMPurify.sanitize(markup, {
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
