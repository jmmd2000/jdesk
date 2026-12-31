import { expect, test } from "vitest";
import { Draft } from "./drafts.svelte";

test("a message keeps its ID until it changes or is sent", () => {
  const draft = new Draft();
  const id = draft.promptID({ text: "Trim the wick" });
  expect(draft.promptID({ text: "Trim the wick" })).toBe(id);
  const changedID = draft.promptID({ text: "Trim both wicks" });
  expect(changedID).not.toBe(id);
  draft.forgetPromptID();
  expect(draft.promptID({ text: "Trim both wicks" })).not.toBe(changedID);
});
