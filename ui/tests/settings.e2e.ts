import { readFile } from "node:fs/promises";
import { expect, type Page } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { drawTideChart } from "./fakeHelper/pictures";
import { expectNoSidewaysScroll, test, watchProblems } from "./page";

let problems: string[];

test.beforeEach(({ page }) => {
  problems = watchProblems(page);
});

async function openSettings(page: Page): Promise<void> {
  await page.goto("/");
  await page.getByRole("link", { name: "Settings" }).click();
  await expect(page.getByRole("region", { name: "Backups" })).toBeVisible();
}

test("a theme, a text size and a density that were picked are there from the first paint, also after a reload", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await openSettings(page);
  const scheme = () => page.evaluate(() => getComputedStyle(document.documentElement).colorScheme);
  await page.getByRole("button", { name: "Dark" }).click();
  expect(await scheme()).toBe("dark");
  const heading = page.getByRole("heading", { name: "Appearance" });
  const fontSize = () => heading.evaluate(element => parseFloat(getComputedStyle(element).fontSize));
  const normalSize = await fontSize();
  await page.getByRole("button", { name: "Largest" }).click();
  expect(await fontSize()).toBeCloseTo(normalSize * 1.25);
  await page.getByRole("button", { name: "Compact" }).click();
  await expectNoSidewaysScroll(page);

  // Without the interface's own script, only the one in the page itself has run. It loads the page again once, and then says so.
  await page.route("**/_app/**/*.js", route => route.abort());
  await page.reload({ waitUntil: "commit" });
  await expect(page.getByText("jdesk did not load.")).toBeVisible();
  expect(await page.evaluate(() => ({ ...document.documentElement.dataset }))).toMatchObject({ theme: "dark", textSize: "largest", density: "compact" });
  await page.unroute("**/_app/**/*.js");

  await openSettings(page);
  await page.getByRole("group", { name: "Theme" }).getByRole("button", { name: "System" }).click();
  expect(await scheme()).toBe("light dark");
  await page.getByRole("button", { name: "Normal" }).click();
  expect(await fontSize()).toBe(normalSize);
});

test("the page fits a phone, with a server's form open and an agent that is not signed in", async ({ page }) => {
  await openSettings(page);
  await expectNoSidewaysScroll(page);
  await page.getByRole("button", { name: "Edit lanterns" }).click();
  await expect(page.getByLabel("Header value")).toHaveAttribute("placeholder", "Set");
  await expectNoSidewaysScroll(page);
  await page.getByRole("button", { name: "Cancel" }).click();

  const agents = page.getByRole("region", { name: "Agents" });
  await expect(agents.getByText("codex login")).toBeVisible();
  await agents.getByRole("listitem").filter({ hasText: "Codex" }).getByRole("button").click();
  await expect(agents.getByText("codex login")).toBeHidden();
  // A variable of the helper sets this one.
  await expect(page.getByRole("spinbutton", { name: "Sleep after" })).toHaveCount(0);
  await expect(page.getByText("Set by JDESK_IDLE_MINUTES")).toBeVisible();
  expect(problems).toEqual([]);
});

test("with summaries off, a chat has no Summary panel", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const panel = page.getByRole("region", { name: "Summary", exact: true });
  for (const isOff of [true, false]) {
    await openSettings(page);
    await page.getByRole("switch", { name: "Summaries" }).click();
    await page.getByRole("region", { name: "Chats" }).first().getByRole("link", { name: "Tide alerts" }).click();
    await expect(page.getByRole("region", { name: "Usage", exact: true })).toBeVisible();
    await expect(page.getByRole("region", { name: "Changes", exact: true })).toBeVisible();
    await expect(panel).toBeVisible({ visible: !isOff });
  }
  expect(problems).toEqual([]);
});

test("the MCP panel tells of the servers of the open chat and leads to the list in the settings", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1500 });
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  const panel = page.getByRole("region", { name: "MCP", exact: true });
  await expect(panel.getByText("13 calls")).toBeVisible();
  const bars = panel.getByRole("list", { name: "Calls of harbour-log by turn" });
  await expect(bars.getByRole("listitem")).toHaveText(["Turn 3: 3 calls", "Turn 4: 1 call", "Turn 8: 5 calls", "Turn 9: 2 calls", "Turn 13: 1 call", "Turn 19: 1 call"]);
  await expect(panel.getByRole("region", { name: "Not used" }).getByText("Didn't start")).toBeVisible();

  await page.goto(`/chat/${chatIDs.long}`);
  await expect(page.getByRole("region", { name: "Summary", exact: true })).toBeVisible();
  await expect(panel).toBeHidden();
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  await panel.getByRole("button", { name: "Settings" }).click();
  await expect(page.getByRole("region", { name: "MCP servers" })).toBeInViewport();
  expect(problems).toEqual([]);
});

test("a server gets an image of the user's own, also one from an agent's config, and its mark back", async ({ page }) => {
  await openSettings(page);
  const servers = page.getByRole("region", { name: "MCP servers" });
  const choose = async (name: string, buffer: Buffer) => {
    const [chooser] = await Promise.all([page.waitForEvent("filechooser"), servers.getByRole("button", { name: "Choose image" }).click()]);
    await chooser.setFiles({ name, mimeType: "image/png", buffer });
  };
  await servers.getByRole("button", { name: "Image of weather" }).click();
  await choose("weather.png", Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"/>'));
  await expect(servers.getByRole("alert")).toHaveText("Not a PNG, JPEG, WebP or GIF image.");
  await choose("weather.png", drawTideChart([31, 78, 95]));
  // One in the row and one beside the buttons.
  // The marks of the agents are images too.
  const images = servers.locator('img[src^="/content/"]');
  await expect(images).toHaveCount(2);
  await expect(servers.getByRole("alert")).toHaveCount(0);
  const size = () => images.first().evaluate((image: HTMLImageElement) => image.decode().then(() => [image.naturalWidth, image.naturalHeight]));
  expect(await size()).toEqual([128, 128]);
  await expectNoSidewaysScroll(page);

  await page.reload();
  await expect(images).toHaveCount(1);
  await servers.getByRole("button", { name: "Image of weather" }).click();
  await servers.getByRole("button", { name: "Use the mark" }).click();
  await expect(images).toHaveCount(0);
  expect(problems).toEqual([]);
});

test("a server of an agent is switched on for every agent, and one with its name then has no switch", async ({ page }) => {
  await openSettings(page);
  const servers = page.getByRole("region", { name: "MCP servers" });
  const row = (agent: string) => servers.getByRole("listitem").filter({ hasText: "signals" }).filter({ hasText: agent });
  await row("Codex").getByRole("switch").click();
  await expect(row("Codex").getByRole("switch")).toBeChecked();
  await expect(row("Claude Code").getByRole("switch")).toHaveCount(0);
  await row("Codex").getByRole("switch").click();
  await expect(row("Claude Code").getByRole("switch")).not.toBeChecked();
  await expect(servers.getByRole("listitem").filter({ hasText: "ship-log" }).getByRole("switch")).toHaveCount(0);
  // One row, although Antigravity has it too.
  await expect(servers.getByRole("listitem").filter({ hasText: "lanterns" })).toHaveCount(1);
  await expectNoSidewaysScroll(page);
  expect(problems).toEqual([]);
});

test("the summary of a project says what an update takes before it starts", async ({ page }) => {
  await page.goto("/new");
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type("~/lighthouse");
  await page.keyboard.press("Enter");
  const card = page.getByRole("region", { name: "Summary of lighthouse" });
  await expect(card.getByText("2 chats with newer turns")).toBeVisible();
  await card.getByRole("button", { name: "Update" }).click();
  await expect(card.getByText("Sums up 2 chats first. Takes 3 turns")).toBeVisible();
  await expectNoSidewaysScroll(page);
  await card.getByRole("button", { name: "Cancel" }).click();
  await card.getByRole("button", { name: "Update" }).click();
  await card.getByRole("button", { name: "Update" }).click();
  await expect(card.getByText("Writing")).toBeVisible();
  await expect(card.getByText("Writing")).toBeHidden();
  await expect(card.getByText("2 chats with newer turns")).toBeHidden();
  await card.getByRole("link").first().click();
  await expect(page).toHaveURL(/\/chat\//);
  expect(problems).toEqual([]);
});

test("the backup folder is changed once it passes the check, and a backup is made there", async ({ page }) => {
  await openSettings(page);
  const backups = page.getByRole("region", { name: "Backups" });
  await backups.getByRole("switch", { name: "Daily backup" }).click();
  await expect(backups.getByText("Off", { exact: true })).toBeVisible();
  await backups.getByRole("switch", { name: "Daily backup" }).click();

  await backups.getByRole("button", { name: "Change" }).click();
  await backups.getByLabel("Folder").fill("/mnt/e/photos");
  await backups.getByRole("button", { name: "Save" }).click();
  await expect(backups.getByRole("alert")).toContainText("It holds other files");
  await backups.getByLabel("Folder").fill("/mnt/e/shared/jdesk");
  await backups.getByRole("button", { name: "Save" }).click();
  await expect(backups.getByText("The old backups stay in")).toBeVisible();
  await expect(backups.getByText("PC\\Keeper")).toBeVisible();
  await expect(backups.getByText("None yet")).toBeVisible();
  await expectNoSidewaysScroll(page);
  await backups.getByRole("button", { name: "Back up now" }).click();
  await expect(backups.getByText("Backing up")).toBeVisible();
  await expect(backups.getByText("Today")).toBeVisible();

  await backups.getByRole("button", { name: "Change" }).click();
  await backups.getByLabel("Folder").fill("/mnt/f/gone");
  await backups.getByRole("button", { name: "Save" }).click();
  await expect(backups.getByText("No backup is made until it is back")).toBeVisible();
  expect(problems).toEqual([]);
});

test("the background goes on, says why when Windows can't do it, and goes off", async ({ page }) => {
  await openSettings(page);
  const toggle = page.getByRole("switch", { name: "Keep jdesk running in the background" });
  await expect(toggle).toHaveAttribute("aria-checked", "false");
  await toggle.click();
  await expect(page.getByText("Turning on")).toBeVisible();
  await expect(page.getByText("Turning on")).toBeHidden();
  await expect(toggle).toHaveAttribute("aria-checked", "true");
  await expect(page.getByRole("alert")).toHaveCount(0);

  await toggle.click();
  await expect(page.getByText("Turning off")).toBeHidden();
  await toggle.click();
  await expect(page.getByRole("alert")).toContainText("WSL_E_DISTRO_NOT_FOUND");
  await expectNoSidewaysScroll(page);
  await page.reload();
  await expect(page.getByRole("alert")).toContainText("WSL_E_DISTRO_NOT_FOUND");
});

test("a report is shown before it is saved as a file", async ({ page }) => {
  await openSettings(page);
  await page.getByRole("button", { name: "Show", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Report" });
  await expect(dialog).toContainText("the log of jdesk 1.2.3");
  const download = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Save" }).click();
  const file = await (await download).path();
  expect(await readFile(file, "utf8")).toMatch(/^jdesk report/);
  await expect(dialog).toBeHidden();
});
