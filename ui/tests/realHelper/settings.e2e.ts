import { readFileSync } from "node:fs";
import path from "node:path";
import { expect } from "@playwright/test";
import { expectIdle, test } from "./page";
import { ends, says } from "./script";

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
