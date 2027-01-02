import { once } from "node:events";
import path from "node:path";
import { Worker } from "node:worker_threads";
import { expect, test as base, type ConsoleMessage, type FrameLocator, type Locator, type Page } from "@playwright/test";
import { API_VERSION } from "../src/lib/generated/api";
import type { FakeHelperPorts } from "./fakeHelper/server";
import { startPath } from "./fakeHelper/signIns";
import { findFreePort } from "./freePort";

const fakeHelper = path.join(import.meta.dirname, "fakeHelper/main.ts");

/** A test with a fake helper of its own, in a browser that is not signed in. */
export const signedOutTest = base.extend<{ previewPages: number }, { helperPorts: FakeHelperPorts }>({
  previewPages: [0, { option: true }],
  helperPorts: [
    // eslint-disable-next-line no-empty-pattern -- Playwright reads the names of the fixtures from the pattern
    async ({}, use) => {
      await use({ interface: await findFreePort(), artefacts: await findFreePort(), outside: await findFreePort() });
    },
    { scope: "worker" },
  ],
  baseURL: async ({ helperPorts, previewPages }, use) => {
    const { interface: port, artefacts, outside } = helperPorts;
    // A thread starts with nothing that an earlier test changed, and it ends with its worker.
    const helper = new Worker(fakeHelper, { argv: [port, artefacts, outside, previewPages] });
    await once(helper, "message");
    await use(`http://127.0.0.1:${port}`);
    await helper.terminate();
  },
});

/** A test in a browser that is signed in to the fake helper. */
export const test = signedOutTest.extend({
  context: async ({ context }, use) => {
    const page = await context.newPage();
    await page.goto(startPath);
    await expect(page).toHaveURL("/");
    await page.close();
    await use(context);
  },
});

/** Whether a message is about an artefact, which is a page from another port. The browser reports all that it keeps the page from. */
function isAboutArtefact(page: Page, message: ConsoleMessage): boolean {
  const { url } = message.location();
  return url !== "" && new URL(url).origin !== new URL(page.url()).origin;
}

/** Page errors and console errors, as they come. The browser reports a break of the content policy as a console error. */
export function watchProblems(page: Page): string[] {
  const problems: string[] = [];
  page.on("pageerror", error => problems.push(`crash: ${error.message}`));
  page.on("console", message => {
    if (message.type() === "error" && !isAboutArtefact(page, message)) problems.push(`console: ${message.text()}`);
  });
  return problems;
}

/** The page of the open artefact. The small pictures of artefacts are frames too. */
export function openFrame(page: Page): FrameLocator {
  return page.locator("article .view").frameLocator("iframe");
}

/** Turns the scripts of the open artefact on or off, and leaves the menu closed. */
export async function setScripts(page: Page, isOn: boolean): Promise<void> {
  await page.getByRole("article").getByRole("button", { name: "More", exact: true }).click();
  const scripts = page.getByRole("menuitemcheckbox", { name: "Scripts" });
  await expect(scripts).toHaveAttribute("aria-checked", String(!isOn));
  await scripts.click();
  await expect(scripts).toHaveAttribute("aria-checked", String(isOn));
  await page.keyboard.press("Escape");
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
  // The page hears of a scroll at its next frame. Until then the button still looks ready.
  await button.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  await expect(button).toHaveAttribute("aria-disabled", "false");
  await clickAtOnce(button);
}
