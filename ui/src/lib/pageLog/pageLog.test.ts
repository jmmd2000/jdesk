import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PageEvent, PageLine } from "$lib/generated/api";
import { mostInAMinute, mostWaiting, PageLog } from "./pageLog";

let sent: PageLine[][];
let isReachable: boolean;
let log: PageLog;

const closed = (code: number): PageEvent => ({ kind: "socket_closed", code });
const codes = () => sent.flat().map(({ event, count }) => (event.kind === "socket_closed" ? `${event.code} x${count}` : ""));

beforeEach(() => {
  vi.useFakeTimers();
  sent = [];
  isReachable = true;
  log = new PageLog({
    readPage: () => "/chat",
    send: async lines => {
      if (!isReachable) throw new Error("no connection");
      sent.push(lines);
    },
  });
});

afterEach(() => {
  vi.useRealTimers();
});

test("a line that comes again and again goes out once, and then once a minute with its count", async () => {
  for (let time = 0; time < 90; time++) {
    for (let again = 0; again < 10; again++) log.note(closed(1));
    await vi.advanceTimersByTimeAsync(1_000);
  }
  expect(codes()).toEqual(["1 x10", "1 x610"]);
});

test("lines wait while the helper can't be reached, a few at most", async () => {
  isReachable = false;
  for (let code = 0; code < 50; code++) log.note(closed(code));
  await vi.advanceTimersByTimeAsync(5_000);
  log.note(closed(0));
  expect(sent).toEqual([]);
  isReachable = true;
  await log.flush();
  expect(codes()).toHaveLength(mostWaiting);
  expect(codes()[0]).toBe("0 x2");
});

test("a page sends only so many lines in a minute", async () => {
  for (let code = 0; code < 200; code++) {
    log.note(closed(code));
    await vi.advanceTimersByTimeAsync(250);
  }
  expect(sent.flat()).toHaveLength(mostInAMinute);
});
