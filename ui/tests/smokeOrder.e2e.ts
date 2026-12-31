import { expect, type Page } from "@playwright/test";
import { firstLayout, savedPart } from "../src/lib/shell/layout";
import { askHelper, watchProblems, test } from "./page";

/** What went wrong in the page. */
let problems: string[];

test.use({ viewport: { width: 1440, height: 900 } });

test.beforeEach(async ({ page }) => {
  problems = watchProblems(page);
  await page.goto("/desk");
  await askHelper(page, "layout.set", { layout: savedPart(firstLayout) });
});

/** The names of the sections of the chat list, in order. */
function sections(page: Page) {
  return page.getByRole("region", { name: "Chats", exact: true }).locator("h3 .name");
}

test("a project's section is dragged by its header or moved with its menu, and stays there after a reload", async ({ page }) => {
  await expect(sections(page)).toHaveText(["lighthouse", "paper-boats", "orchard", "Unfiled"]);
  const header = (name: string) => page.getByRole("region", { name, exact: true }).getByRole("button", { name, exact: false }).first();
  for (const name of ["lighthouse", "paper-boats"]) await header(name).click();

  await header("orchard").hover();
  await page.mouse.down();
  const target = await header("lighthouse").boundingBox();
  await page.mouse.move(100, (target?.y ?? 0) + 30, { steps: 3 });
  await page.mouse.move(100, (target?.y ?? 0) + 4, { steps: 3 });
  await page.mouse.up();
  await expect(sections(page)).toHaveText(["orchard", "lighthouse", "paper-boats", "Unfiled"]);
  // A drag is not a click, so the section is still open.
  await expect(header("orchard")).toHaveAttribute("aria-expanded", "true");

  await header("lighthouse").focus();
  await page.keyboard.press("Shift+F10");
  await expect(page.getByRole("menuitem", { name: "Move up" })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(sections(page)).toHaveText(["orchard", "paper-boats", "lighthouse", "Unfiled"]);
  await expect(header("lighthouse")).toBeFocused();

  await page.reload();
  await expect(sections(page)).toHaveText(["orchard", "paper-boats", "lighthouse", "Unfiled"]);
  await askHelper(page, "layout.set", { layout: savedPart(firstLayout) });
  expect(problems).toEqual([]);
});

test("a menu stays open while another part of the page scrolls, and closes when its own list does", async ({ page }) => {
  const header = page.getByRole("region", { name: "lighthouse", exact: true }).getByRole("button").first();
  const menu = page.getByRole("menuitem", { name: "Move down" });
  await header.click({ button: "right" });
  await expect(menu).toBeVisible();

  await page.evaluate(() => {
    const other = document.createElement("div");
    other.style.cssText = "position: fixed; inset: auto 0 0 auto; width: 9px; height: 9px; overflow: auto";
    const tall = document.createElement("p");
    tall.style.height = "99px";
    other.append(tall);
    document.body.append(other);
    other.scrollTop = 50;
  });
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await expect(menu).toBeVisible();

  await page.getByRole("region", { name: "Unfiled", exact: true }).evaluate(section => section.scrollIntoView());
  await expect(menu).toBeHidden();
});
