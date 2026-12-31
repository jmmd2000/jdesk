import { expect, test } from "vitest";
import type { McpServer } from "$lib/messages/replies";
import { emptyValue, toDraft, toServer } from "./serverDraft";

const server: McpServer = {
  id: "one",
  name: "tides",
  is_on: true,
  connection: {
    kind: "command",
    command: "npx",
    arguments: ["tide-tables", "North pier"],
    variables: [
      { name: "TIDES_TOKEN", value: null, is_secret: true },
      { name: "TIDES_PLACE", value: "", is_secret: false },
    ],
  },
};

test("a server that is opened and saved again keeps its secret and its empty value", () => {
  expect(toServer(toDraft(server))).toEqual(server);
});

test("a new text replaces the secret, and an empty row is left out", () => {
  const draft = toDraft(server);
  draft.variables[0].text = "another-token";
  draft.variables.push(emptyValue());
  const saved = toServer(draft);
  expect(saved?.connection).toMatchObject({ variables: [{ name: "TIDES_TOKEN", value: "another-token", is_secret: true }, { name: "TIDES_PLACE" }] });
});
