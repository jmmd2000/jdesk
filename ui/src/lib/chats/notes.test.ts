import { expect, test } from "vitest";
import { readNote } from "./notes";

test("the sections are read from headings of any form, with what is under each", () => {
  const done = { title: "Done", text: "The queue.\n\n### Tests\n42 pass." };
  const others = [
    { title: "Decided", text: "- Three tries" },
    { title: "Left", text: "" },
  ];
  expect(readNote("## Done\nThe queue.\n\n### Tests\n42 pass.\n\n## Decided\n- Three tries\n\n## Left\n")).toEqual([done, ...others]);
  expect(readNote("\r\n**Done**\r\nThe queue.\r\n\r\n### Tests\r\n42 pass.\r\n**Decided:**\r\n- Three tries\r\nLEFT:")).toEqual([done, ...others]);
});

test("a word in a sentence, in a list or in code is not a heading", () => {
  const text = "Done\n- Left: nothing\nDecided to wait\n```sh\n# Left\n```";
  expect(readNote(`# Done\n${text}\n# Decided\nYes\n# Left\nNo`)?.[0].text).toBe(text);
});

test("a note is shown whole when its sections would leave something out", () => {
  const sections = "## Done\nA\n## Decided\nB\n## Left\nC";
  expect(readNote(sections)).not.toBeNull();
  expect(readNote(`The key is changed.\n${sections}`)).toBeNull();
  expect(readNote(`${sections}\n## Done\nD`)).toBeNull();
  expect(readNote("## Done\nA\n## Left\nC")).toBeNull();
  expect(readNote("Nothing was decided.")).toBeNull();
});
