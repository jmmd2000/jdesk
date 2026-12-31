import { expect, type Page } from "@playwright/test";

/** Page errors and console errors, as they come. The browser reports a break of the content policy as a console error. */
export function watchProblems(page: Page): string[] {
  const problems: string[] = [];
  page.on("pageerror", error => problems.push(`crash: ${error.message}`));
  page.on("console", message => {
    if (message.type() === "error") problems.push(`console: ${message.text()}`);
  });
  return problems;
}

/** The page itself never scrolls, so each part that scrolls down is checked for sideways scroll too. */
export async function expectNoSidewaysScroll(page: Page): Promise<void> {
  const tooWide = await page.evaluate(() =>
    [document.documentElement, ...document.querySelectorAll("nav, main, main > *")].filter(element => element.scrollWidth > element.clientWidth).map(element => element.outerHTML.slice(0, 80))
  );
  expect(tooWide).toEqual([]);
}
