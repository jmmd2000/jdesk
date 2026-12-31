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

/** Sends one request to the fake helper, as another window would. The page has to be on the interface already. */
export function askHelper(page: Page, method: string, params: object): Promise<Record<string, unknown>> {
  return page.evaluate(
    message =>
      new Promise<Record<string, unknown>>(resolve => {
        const socket = new WebSocket("/api");
        socket.onopen = () => socket.send(JSON.stringify(message));
        socket.onmessage = event => {
          const reply = JSON.parse(event.data);
          if (reply.id !== message.id) return;
          socket.close();
          resolve(reply.result);
        };
      }),
    { jsonrpc: "2.0", id: 1, method, params }
  );
}

/** Starts a chat in another window with a message, and returns the chat's ID. */
export async function startChat(page: Page, text: string): Promise<string> {
  const { chat_id: chatID } = await askHelper(page, "chat.start", { folder: "~/notes", agent: "claude", text });
  return String(chatID);
}
