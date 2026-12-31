import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect } from "@playwright/test";
import { expectIdle, test } from "./page";
import { drawTideChart } from "../fakeHelper/pictures";
import { ends, says, update } from "./script";

const token = "made-up-lantern-4417";

test("a new chat starts with the model and the mode of the settings, in every window", async ({ page, helper, context }) => {
  helper.makeFolder("notes", { prompts: { Hello: [says("Hello."), ends()] } });
  // An agent that lists its commands at once is asked what it offers in no time.
  helper.writeUsualScript({ commands: [{ name: "review", description: "Review" }], prompts: {} });
  await page.getByRole("link", { name: "Settings" }).click();
  const section = page.getByRole("region", { name: "New chats" });
  await section.getByRole("button", { name: "Model: Same as last chat" }).click();
  const models = page.getByRole("menuitemradio", { name: "LARGE" });
  await expect(models).toHaveCount(3);
  await models.nth(1).click();
  await section.getByRole("button", { name: /^Effort/ }).click();
  await page.getByRole("menuitemradio", { name: "HIGH" }).click();
  await section.getByRole("button", { name: /^Mode:/ }).click();
  await page.getByRole("menuitemradio", { name: "Plan" }).click();
  await expect(section.getByRole("button", { name: "Mode: Plan" })).toBeVisible();

  const other = await context.newPage();
  await other.goto("/new");
  await expect(other.getByRole("button", { name: "Model: LARGE, Codex" })).toBeVisible();
  await expect(other.getByRole("button", { name: "Effort: HIGH" })).toBeVisible();
  await expect(other.getByRole("button", { name: "Mode: Plan" })).toBeVisible();
  await other.getByRole("button", { name: /^Folder/ }).click();
  await other.keyboard.type("~/notes");
  await other.keyboard.press("Enter");
  await other.getByLabel("Message").fill("Hello");
  await other.getByRole("button", { name: "Send" }).click();
  await expect(other.getByText("Hello.", { exact: true })).toBeVisible();
  await expectIdle(other);
  await expect(other.getByRole("button", { name: "Model: LARGE, Codex" })).toBeVisible();
  await expect(other.getByRole("button", { name: "Mode: Plan" })).toBeVisible();
});

test("a server is added once and handed to a chat, and its token never comes back", async ({ page, helper }) => {
  helper.makeFolder("notes", { prompts: { Hello: [says("Hello."), ends()] } });
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Add server" }).click();
  await page.getByLabel("Name", { exact: true }).fill("lanterns");
  await page.getByLabel("Address", { exact: true }).fill("lanterns.example");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("alert")).toContainText("The address must start with");
  await page.getByLabel("Address", { exact: true }).fill("https://lanterns.example/mcp");
  await page.getByRole("button", { name: "Add header" }).click();
  await page.getByLabel("Header name").fill("Authorization");
  await page.getByLabel("Header value").fill(`Bearer ${token}`);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("https://lanterns.example/mcp")).toBeVisible();
  await expect(page.getByText("Antigravity keeps its token as plain text")).toBeVisible();

  // Saved again under another name, with the token left alone.
  await page.getByRole("button", { name: "Edit lanterns" }).click();
  await expect(page.getByLabel("Header value")).toHaveValue("");
  await page.getByLabel("Name", { exact: true }).fill("lamps");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("switch", { name: "lamps" })).toBeChecked();

  await page.goto("/new");
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type("~/notes");
  await page.keyboard.press("Enter");
  await page.getByLabel("Message").fill("Hello");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Hello.", { exact: true })).toBeVisible();
  const handed = readFileSync(path.join(helper.home, "servers.txt"), "utf8");
  expect(handed).toContain(`"name":"lamps"`);
  expect(handed).toContain(`Bearer ${token}`);

  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Edit lamps" }).click();
  await page.getByRole("button", { name: "Remove", exact: true }).click();
  await page.getByRole("button", { name: "Remove", exact: true }).click();
  await expect(page.getByRole("region", { name: "MCP servers" }).getByText("None")).toBeVisible();
});

test("a server in Claude's config is handed to Codex once it is switched on, and the page has no key of it", async ({ page, helper }) => {
  const headers = { Authorization: `Bearer ${token}` };
  writeFileSync(path.join(helper.home, ".claude.json"), JSON.stringify({ mcpServers: { ferries: { type: "http", url: "https://ferries.example/mcp", headers } } }));
  helper.makeFolder("notes", { prompts: { Hello: [says("Hello."), ends()] } });
  const received: string[] = [];
  page.on("websocket", socket => socket.on("framereceived", ({ payload }) => received.push(String(payload))));
  await page.reload();
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("switch", { name: "Use ferries in every agent" }).click();
  await expect(page.getByRole("switch", { name: "Use ferries in every agent" })).toBeChecked();

  await page.goto("/new");
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type("~/notes");
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: /^Model/ }).click();
  await page.getByRole("menuitemradio", { name: "LARGE" }).nth(1).click();
  await page.getByLabel("Message").fill("Hello");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Hello.", { exact: true })).toBeVisible();
  expect(readFileSync(path.join(helper.home, "servers.txt"), "utf8")).toContain(`Bearer ${token}`);
  expect(received.join()).toContain("ferries");
  expect(received.join()).not.toContain(token);
  expect(received.join()).not.toContain("ferries.example");
});

test("the bars of a server follow a turn that runs, and its image comes from the helper", async ({ page, helper }) => {
  const reads = (id: string) => update("tool_call", { toolCallId: id, title: "tides: read", kind: "other", status: "completed", _meta: { claudeCode: { toolName: "mcp__tides__read" } } });
  helper.makeFolder("notes", { prompts: { Read: [reads("1"), ends()], More: [reads("2"), reads("3"), "wait_for_cancel", ends("cancelled")] } });
  await page.goto("/new");
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type("~/notes");
  await page.keyboard.press("Enter");
  await page.getByLabel("Message").fill("Read");
  await page.getByRole("button", { name: "Send" }).click();
  const bars = page.getByRole("list", { name: "Calls of tides by turn" }).getByRole("listitem");
  await expect(bars).toHaveText(["Turn 1: 1 call"]);
  await expectIdle(page);
  await page.getByLabel("Message").fill("More");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(bars).toHaveText(["Turn 1: 1 call", "Turn 2: 2 calls"]);
  await page.getByRole("button", { name: "Stop" }).click();
  await expectIdle(page);

  const chat = page.url();
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Add server" }).click();
  await page.getByLabel("Name", { exact: true }).fill("tides");
  await page.getByLabel("Address", { exact: true }).fill("https://tides.example/mcp");
  await page.getByRole("button", { name: "Save" }).click();
  await page.getByRole("button", { name: "Edit tides" }).click();
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), page.getByRole("button", { name: "Choose image" }).click()]);
  await chooser.setFiles({ name: "tides.png", mimeType: "image/png", buffer: drawTideChart([31, 78, 95]) });
  await expect(page.getByRole("button", { name: "Use the mark" })).toBeVisible();
  await page.goto(chat);
  const image = page.getByRole("region", { name: "MCP", exact: true }).locator("img");
  await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBe(128);
});
