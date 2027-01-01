import type { Browser, BrowserName, BrowserWords, CodePlace, ErrorName, ErrorSource, PageEvent, PageKind } from "$lib/generated/api";

// A line for the log is made only of the words that are listed here and of the names of the app's own files, because a page holds chats.

const mostPlaces = 3;

/** The words of a browser, each with what it says around them. The first one that fits counts. */
const knownWords: [RegExp, BrowserWords][] = [
  [/^Cannot read properties of undefined/, "Cannot read properties of undefined"],
  [/^Cannot read properties of null/, "Cannot read properties of null"],
  [/^Cannot set properties of undefined/, "Cannot set properties of undefined"],
  [/^Cannot set properties of null/, "Cannot set properties of null"],
  [/ is not a function/, "is not a function"],
  [/ is not a constructor/, "is not a constructor"],
  [/ is not defined$/, "is not defined"],
  [/ is not iterable/, "is not iterable"],
  [/^(?:Cannot access .* before initialization|can't access lexical declaration)/, "Cannot access a variable before initialization"],
  [/^(?:Assignment to constant variable|invalid assignment to const)/, "Assignment to constant variable"],
  [/^Illegal invocation/, "Illegal invocation"],
  [/^Converting circular structure to JSON/, "Converting circular structure to JSON"],
  [/^(?:Failed to fetch dynamically imported module|error loading dynamically imported module|Importing a module script failed)/, "Failed to fetch dynamically imported module"],
  [/^(?:Failed to fetch|NetworkError when attempting to fetch resource|Load failed)/, "Failed to fetch"],
  [/^(?:Maximum call stack size exceeded|too much recursion)/, "Maximum call stack size exceeded"],
  [/^Invalid array length/i, "Invalid array length"],
  [/^Invalid time value/, "Invalid time value"],
];

const errorNames: Record<ErrorName, true> = {
  ...{ TypeError: true, ReferenceError: true, RangeError: true, SyntaxError: true, URIError: true, EvalError: true, AggregateError: true, ChunkLoadError: true },
  ...{ AbortError: true, TimeoutError: true, NetworkError: true, NotAllowedError: true, NotFoundError: true, InvalidStateError: true, QuotaExceededError: true },
  ...{ SecurityError: true, ZodError: true, RequestError: true, ConnectionLostError: true, Error: true, "another error": true },
};

function isErrorName(name: string): name is ErrorName {
  return Object.hasOwn(errorNames, name);
}

/** Anything can be thrown, and the name of an error can be any text. */
export function nameOf(name: unknown): ErrorName {
  if (name === "$ZodError") return "ZodError";
  return typeof name === "string" && isErrorName(name) ? name : "another error";
}

export function wordsOf(message: string): BrowserWords | null {
  return knownWords.find(([form]) => form.test(message))?.[1] ?? null;
}

/** The path of one of the app's own files. Null for any other address. */
export function ownFile(address: string): string | null {
  const url = URL.parse(address, location.href);
  if (url?.origin !== location.origin) return null;
  return /^\/(?:_app|src)\/[\w./@+[\]-]+$/.test(url.pathname) ? url.pathname : null;
}

/** A script that is written in the page itself has the address of the page. */
export function placeOf(address: string, line: number, column: number): CodePlace | null {
  const isInPage = URL.parse(address)?.pathname === location.pathname;
  const file = isInPage ? "/" : ownFile(address);
  return file === null ? null : { file, line, column };
}

/** The innermost places of the app's own code. The message stands before them in the stack, and it can look like one of them. */
function placesOf({ stack = "", message }: Error): CodePlace[] {
  const start = stack.includes(message) ? stack.lastIndexOf(message) + message.length : 0;
  const places = [...stack.slice(start).matchAll(/(https?:\/\/[^\s()]+):(\d+):(\d+)/g)].map(([, address, line, column]) => placeOf(address, Number(line), Number(column)));
  return places.filter(place => place !== null).slice(0, mostPlaces);
}

export function describeError(from: ErrorSource, error: unknown): PageEvent {
  if (!(error instanceof Error)) return { kind: "error", from, name: "another error", words: null, places: [] };
  return { kind: "error", from, name: nameOf(error.name), words: wordsOf(error.message), places: placesOf(error) };
}

const pageKinds: [RegExp, PageKind][] = [
  [/^\/$/, "/"],
  [/^\/desk$/, "/desk"],
  [/^\/new$/, "/new"],
  [/^\/chat\/[^/]+$/, "/chat"],
  [/^\/chat\/[^/]+\/changes$/, "/chat/changes"],
  [/^\/chat\/[^/]+\/answers$/, "/chat/answers"],
  [/^\/outside\/[^/]+$/, "/outside"],
  [/^\/artefacts$/, "/artefacts"],
  [/^\/archive$/, "/archive"],
  [/^\/search$/, "/search"],
  [/^\/settings$/, "/settings"],
];

/** The kind of page at this path, without the chat that it names. */
export function pageKind(path: string): PageKind {
  return pageKinds.find(([form]) => form.test(path))?.[1] ?? "another page";
}

/** Edge and Safari name another browser too, so the order counts. */
const browserForms: [RegExp, BrowserName][] = [
  [/\bEdg\/(\d+)/, "Edge"],
  [/\bFirefox\/(\d+)/, "Firefox"],
  [/\bChrome\/(\d+)/, "Chrome"],
  [/\bVersion\/(\d+).*\bSafari\//, "Safari"],
];

export function readBrowser(userAgent: string): Browser {
  for (const [form, name] of browserForms) {
    const version = form.exec(userAgent)?.[1];
    if (version) return { name, version: Number(version) };
  }
  return { name: "another browser", version: 0 };
}
