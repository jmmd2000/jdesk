import { expect, test as base, type Locator, type Page } from "@playwright/test";
import { API_VERSION } from "../src/lib/messages/apiVersion";
import { startPath } from "./fakeHelper/signIns";

/** A test in a browser that is signed in. */
export const test = base.extend({
  context: async ({ context }, use) => {
    const page = await context.newPage();
    await page.goto(startPath);
    await expect(page).toHaveURL("/");
    await page.close();
    await use(context);
  },
});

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

/** Sends one request to the fake helper, as another window would. The page has to be on the interface already. */
export function askHelper(page: Page, method: string, params: object): Promise<Record<string, unknown>> {
  return page.evaluate(
    ({ hello, request }) =>
      new Promise<Record<string, unknown>>(resolve => {
        const socket = new WebSocket("/api");
        const send = (message: object) => socket.send(JSON.stringify({ jsonrpc: "2.0", ...message }));
        socket.onopen = () => {
          send({ id: 1, method: "hello", params: { ...hello, page_secret: localStorage.getItem("page_secret") } });
          send({ id: 2, ...request });
        };
        socket.onmessage = event => {
          const reply = JSON.parse(event.data);
          if (reply.id !== 2) return;
          socket.close();
          resolve(reply.result);
        };
      }),
    { hello: { api_version: API_VERSION }, request: { method, params } }
  );
}

/** Starts a chat in another window with a message, and returns the chat's ID. */
export async function startChat(page: Page, text: string): Promise<string> {
  const { chat_id: chatID } = await askHelper(page, "chat.start", { folder: "~/notes", agent: "claude", text });
  return String(chatID);
}

/** Clicks a button where it is now, whether it can be clicked or not, and returns the place. */
export async function clickAtOnce(button: Locator): Promise<{ x: number; y: number }> {
  const box = await button.boundingBox();
  if (!box) throw new Error("The button isn't drawn");
  const place = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await button.page().mouse.click(place.x, place.y);
  return place;
}

/** Clicks a button of an approval or a question. Playwright's own click can scroll the card first, and a card that just moved takes no answer. */
export async function clickAnswer(button: Locator): Promise<void> {
  await button.scrollIntoViewIfNeeded();
  await expect(button).toHaveAttribute("aria-disabled", "false");
  await clickAtOnce(button);
}
