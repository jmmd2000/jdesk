import { expect, type Page } from "@playwright/test";
import { firstLayout, savedPart } from "../src/lib/shell/layout";
import { alertPath } from "./fakeHelper/artefacts";
import { chatIDs } from "./fakeHelper/chats";
import { askHelper, expectNoSidewaysScroll, watchProblems, test } from "./page";

/** What went wrong in the page. */
let problems: string[];

test.beforeEach(({ page }) => {
  problems = watchProblems(page);
});

/** Puts the panels where they are at the start. The fake helper keeps the layout from one test to the next. */
async function resetLayout(page: Page): Promise<void> {
  await page.goto("/desk");
  await askHelper(page, "layout.set", { layout: savedPart(firstLayout) });
}

/** The names of the panels in a dock, in order. */
function panelsIn(page: Page, dock: string) {
  return page.getByLabel(dock, { exact: true }).locator("[data-panel] h2");
}

test.describe("on a wide screen", () => {
  test.use({ viewport: { width: 1440, height: 900 } });
  test.beforeEach(({ page }) => resetLayout(page));

  test("a panel is moved with the keys, and is there in another window and after a reload", async ({ page, context }) => {
    await page.goto(`/chat/${chatIDs.tideAlerts}`);
    const other = await context.newPage();
    await other.goto("/desk");
    await expect(panelsIn(other, "Right dock")).toHaveText(["Usage"]);

    await page.getByRole("button", { name: "Move Usage" }).focus();
    await page.keyboard.press("Enter");
    await page.keyboard.press("ArrowDown");
    await expect(page.getByRole("menuitem", { name: "Move to bottom dock" })).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("button", { name: "Move Usage" })).toBeFocused();
    await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
    await expect(panelsIn(other, "Bottom dock")).toHaveText(["Usage"]);

    await page.reload();
    await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
    await expect(panelsIn(page, "Right dock")).toHaveText(["Subagents", "Changes", "Artefacts", "Summary", "MCP"]);
    await expectNoSidewaysScroll(page);
    expect(problems).toEqual([]);
  });

  test("a panel is dragged by its handle, and a dock with no panels closes", async ({ page }) => {
    await page.goto(`/chat/${chatIDs.tideAlerts}`);
    await page.getByRole("button", { name: "Move Usage" }).click();
    await page.getByRole("menuitem", { name: "Move to bottom dock" }).click();
    await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
    const subagents = await page.locator("[data-panel=subagents] h2").boundingBox();
    await page.getByRole("button", { name: "Move Usage" }).hover();
    await page.mouse.down();
    await page.mouse.move(1200, 200, { steps: 3 });
    await page.mouse.move(1200, subagents?.y ?? 0, { steps: 3 });
    await page.mouse.up();
    await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Summary", "MCP"]);

    // A drag that ends on the handle it started on is not a click on it.
    await page.getByRole("button", { name: "Move Usage" }).hover();
    await page.mouse.down();
    await page.mouse.move(1200, 200);
    // The picture of a panel that has just landed doesn't fade in again.
    const animations = await page.locator("[inert] > [data-panel=usage]").evaluate(picture => picture.getAnimations().length);
    expect(animations).toBe(0);
    await page.getByRole("button", { name: "Move Usage" }).hover();
    await page.mouse.up();
    await expect(page.locator("[data-dock=bottom]")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Bottom dock" })).toHaveCount(0);
    await expect(page.getByRole("menu")).toHaveCount(0);
    expect(problems).toEqual([]);
  });

  test("an open artefact takes the place of the right dock, as wide as the chat can give, and keeps that width", async ({ page }) => {
    await page.goto(`/chat/${chatIDs.tideAlerts}`);
    const widthOf = async (name: string) => (await page.locator(name).boundingBox())?.width;
    const dock = page.getByLabel("Right dock", { exact: true }).and(page.locator("aside"));
    const dockWidth = (await dock.boundingBox())?.width;
    await page.locator("main").getByRole("link", { name: alertPath }).click();
    await expect(page.getByRole("article", { name: alertPath })).toBeVisible();
    await expect(dock).toHaveCount(0);

    const edge = page.getByRole("separator", { name: "Width of the artefact" });
    const box = await edge.boundingBox();
    await page.mouse.move((box?.x ?? 0) + 4, 400);
    await page.mouse.down();
    await page.mouse.move(900, 400, { steps: 3 });
    // The pointer goes over the page in the frame and back.
    await page.mouse.move(1_300, 400, { steps: 3 });
    await page.mouse.move(100, 400, { steps: 3 });
    await page.mouse.up();
    await expect.poll(() => widthOf("main")).toBe(380);
    const widest = await widthOf("article");
    await page.setViewportSize({ width: 1_100, height: 900 });
    await expect.poll(() => widthOf("main")).toBe(380);
    await page.setViewportSize({ width: 1_440, height: 900 });
    await page.reload();
    await expect.poll(() => widthOf("article")).toBe(widest);

    await page.getByRole("article").getByRole("button", { name: "Close" }).click();
    expect((await dock.boundingBox())?.width).toBe(dockWidth);
    await expectNoSidewaysScroll(page);
    expect(problems).toEqual([]);
  });

  test("a hidden panel comes back from the list of panels", async ({ page }) => {
    await page.goto(`/chat/${chatIDs.tideAlerts}`);
    await page.getByRole("button", { name: "Move Usage" }).click();
    await page.getByRole("menuitem", { name: "Hide" }).click();
    await expect(panelsIn(page, "Right dock")).toHaveText(["Subagents", "Changes", "Artefacts", "Summary", "MCP"]);
    await page.getByRole("button", { name: "Panels" }).click();
    await page.getByRole("menuitemcheckbox", { name: "Usage" }).click();
    await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Summary", "MCP"]);
  });
});

test("a chat's panels show only with something in them, and the summary on request until another chat is opened", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await resetLayout(page);
  await expect(panelsIn(page, "Right dock")).toHaveText(["Usage"]);
  const chats = page.getByRole("region", { name: "Chats" });
  await chats.getByRole("link", { name: "Winter checks" }).click();
  await expect(page.getByRole("heading", { name: "Winter checks", level: 1 })).toBeVisible();
  await page.getByRole("button", { name: "Panels" }).click();
  await expect(page.getByRole("menuitemcheckbox")).toHaveText(["Chats", "Usage", "Summary"]);
  await page.getByRole("menuitemcheckbox", { name: "Summary" }).click();
  await page.keyboard.press("Escape");
  await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Summary"]);
  await chats.getByRole("link", { name: "Tide alerts" }).click();
  await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Summary", "MCP"]);
  await page.getByRole("link", { name: /^Desk/ }).click();
  await expect(panelsIn(page, "Right dock")).toHaveText(["Usage"]);
  expect(problems).toEqual([]);
});

test("a panel is moved on a phone, and is there after a reload", async ({ page }) => {
  await resetLayout(page);
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  await page.getByRole("button", { name: "Panels" }).click();
  const titles = page.getByRole("dialog").locator("[data-panel] h2");
  await expect(titles).toHaveText(["Usage", "Subagents", "Changes", "Artefacts", "Summary", "MCP"]);
  await expect(page.getByRole("region", { name: "Codex" }).getByText("Used up")).toBeVisible();
  expect(await page.getByRole("dialog").evaluate(element => element.scrollWidth - element.clientWidth)).toBe(0);
  // A scroll closes the menu, so the panel is brought into view first.
  await page.getByRole("region", { name: "Changes" }).getByRole("link").last().scrollIntoViewIfNeeded();
  await page.getByRole("button", { name: "Move Changes" }).scrollIntoViewIfNeeded();
  await page.waitForTimeout(100);
  await page.getByRole("button", { name: "Move Changes" }).click();
  await page.getByRole("menuitem", { name: "Move up" }).click();
  await expect(titles).toHaveText(["Usage", "Changes", "Subagents", "Artefacts", "Summary", "MCP"]);
  await page.reload();
  await page.getByRole("button", { name: "Panels" }).click();
  await expect(titles).toHaveText(["Usage", "Changes", "Subagents", "Artefacts", "Summary", "MCP"]);
  expect(problems).toEqual([]);
});
