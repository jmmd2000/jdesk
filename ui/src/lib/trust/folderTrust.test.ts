import { expect, test, vi } from "vitest";
import { RequestError } from "$lib/data/rpcSocket";
import { FolderTrust } from "./folderTrust.svelte";

vi.mock("$lib/helper.svelte", () => ({
  helper: { actions: { inspectFolder: (folder: string) => Promise.resolve({ folder, runs: [], listed: "list" }), trustFolder: () => Promise.resolve() } },
}));

test("a second question answers the first one with a no", async () => {
  const trust = new FolderTrust();
  const refuse = () => Promise.reject(new RequestError("Refused", "folder_not_trusted"));
  const first = trust.run("/srv/garden", "claude", refuse);
  await vi.waitFor(() => expect(trust.request?.inspection.folder).toBe("/srv/garden"));
  const second = trust.run("/srv/orchard", "claude", refuse);
  await expect(first).resolves.toBeNull();
  expect(trust.request?.inspection.folder).toBe("/srv/orchard");
  trust.request?.answer(false);
  await expect(second).resolves.toBeNull();
});
