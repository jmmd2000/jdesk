import { beforeEach, expect, test, vi } from "vitest";
import { describeError, ownFile, pageKind, readBrowser } from "./pageLines";

const origin = "http://127.0.0.1:4820";

beforeEach(() => {
  vi.stubGlobal("location", new URL(`${origin}/chat/garnet`));
});

function thrown(error: Error, places: string): Error {
  error.stack = `${error.name}: ${error.message}\n${places}`;
  return error;
}

test("an error keeps its type, the browser's own words and the places in the app's code", () => {
  const places = `    at a (${origin}/_app/immutable/one.js:3:14)\n    at chrome-extension://garnet/x.js:1:1\n    at ${origin}/chat/garnet:9:2`;
  const error = thrown(new TypeError("Cannot read properties of undefined (reading 'garnet')"), places);
  expect(describeError("an error that nothing caught", error)).toEqual({
    kind: "error",
    from: "an error that nothing caught",
    name: "TypeError",
    words: "Cannot read properties of undefined",
    places: [
      { file: "/_app/immutable/one.js", line: 3, column: 14 },
      { file: "/", line: 9, column: 2 },
    ],
  });
});

test("nothing that an error says of a chat is kept", () => {
  const marker = "garnet";
  const named = thrown(new Error(marker), "");
  named.name = marker;
  const errors: unknown[] = [
    marker,
    { message: marker },
    named,
    thrown(new TypeError(`${marker} is wrong\n    at ${origin}/_app/${marker}.js:1:1`), ""),
    thrown(new TypeError(`${marker} is not a function`), ""),
    thrown(new SyntaxError(`Unexpected token 'g', "${marker}" is not valid JSON`), ""),
  ];
  for (const error of errors) expect(JSON.stringify(describeError("a promise that nothing caught", error))).not.toContain(marker);
});

test("only the app's own files have a name", () => {
  expect(ownFile("/_app/immutable/assets/a.css?x=garnet")).toBe("/_app/immutable/assets/a.css");
  for (const address of ["/content/garnet", "https://example.com/_app/garnet.js", "blob:garnet", "/_app/gar%20net.js"]) expect(ownFile(address)).toBeNull();
});

test("a page is named without its chat", () => {
  expect(["/", "/chat/garnet", "/chat/garnet/changes", "/outside/garnet", "/garnet"].map(pageKind)).toEqual(["/", "/chat", "/chat/changes", "/outside", "another page"]);
});

test("a browser that names others too is told apart", () => {
  const chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
  expect(readBrowser(chrome)).toEqual({ name: "Chrome", version: 143 });
  expect(readBrowser(`${chrome} Edg/143.0.0.0`)).toEqual({ name: "Edge", version: 143 });
  expect(readBrowser("garnet")).toEqual({ name: "another browser", version: 0 });
});
