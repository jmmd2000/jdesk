import { beforeEach, expect, test } from "vitest";
import { endRun, hasRun, passRun, startRun } from "./loadingRun";

beforeEach(() => {
  endRun("session");
  endRun("chat");
});

test("a session's wait goes on, with the same look, on the screen of the chat it became", () => {
  const first = startRun("session", 100, () => "tide");
  passRun("session", "chat");
  expect(hasRun("session")).toBe(false);
  expect(startRun("chat", 900, () => "sand")).toEqual({ ...first, id: "chat" });
});

test("another chat starts a wait of its own", () => {
  startRun("session", 100, () => "tide");
  expect(startRun("chat", 900, () => "sand")).toMatchObject({ seed: "chat", style: "sand", startedAt: 900 });
});

test("a chat that is opened again after its wait starts a new one", () => {
  startRun("chat", 100, () => "tide");
  endRun("chat");
  expect(startRun("chat", 900, () => "sand").startedAt).toBe(900);
});
