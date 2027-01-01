import { expect, test as base, type Page } from "@playwright/test";
import { watchProblems } from "../page";
import { buildHelper, RealHelper, startLimit } from "./helper";

interface TestFixtures {
  helper: RealHelper;
  /** What went wrong in the page. */
  problems: string[];
}

/** A test with a helper of its own, in a browser that signed in the way a person does. Nothing may be left of either at its end. */
export const test = base.extend<TestFixtures, { programs: void }>({
  programs: [
    // eslint-disable-next-line no-empty-pattern -- Playwright reads the names of the fixtures from the pattern
    async ({}, use) => {
      buildHelper();
      await use();
    },
    { scope: "worker", auto: true, timeout: 600_000 },
  ],
  helper: [
    // eslint-disable-next-line no-empty-pattern -- as above
    async ({}, use, testInfo) => {
      const helper = await RealHelper.start();
      try {
        await use(helper);
        if (testInfo.errors.length > 0) console.warn(helper.readLog());
      } finally {
        await helper.stop();
        const left = [...helper.listScopes(), ...helper.listProcesses()];
        helper.remove();
        expect(left).toEqual([]);
      }
    },
    // The start and the end take none of the test's own time.
    { timeout: 2 * startLimit },
  ],
  baseURL: async ({ helper }, use) => use(helper.origin),
  page: async ({ page, helper }, use) => {
    await page.goto(helper.makeStartAddress());
    await expect(page).toHaveURL("/");
    await use(page);
  },
  problems: [
    async ({ page }, use) => {
      const problems = watchProblems(page);
      await use(problems);
      expect(problems).toEqual([]);
    },
    { auto: true },
  ],
});

const agentOrder = ["Claude Code", "Codex", "Antigravity"];

/** Fills in a new chat, and presses Send. The agent is the usual one, unless `agent` names another. */
export async function sendFirstPrompt(page: Page, folder: string, text: string, agent?: string): Promise<void> {
  await page.getByRole("button", { name: "New chat" }).click();
  if (agent !== undefined) {
    await page.getByRole("button", { name: /^Model: SMALL/ }).click();
    // Each agent has a model of this name, under the agent's own.
    const models = page.getByRole("menu").getByRole("menuitemradio", { name: "SMALL" });
    await expect(models).toHaveCount(agentOrder.length);
    await models.nth(agentOrder.indexOf(agent)).click();
  }
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type(folder);
  await page.keyboard.press("Enter");
  await page.getByLabel("Message").fill(text);
  await page.getByRole("button", { name: "Send" }).click();
}

export async function startChat(page: Page, folder: string, text: string, agent?: string): Promise<void> {
  await sendFirstPrompt(page, folder, text, agent);
  await expect(page).toHaveURL(/\/chat\//);
  await expect(page.locator(".prompt").last()).toHaveText(text);
}

export async function send(page: Page, text: string): Promise<void> {
  await page.getByLabel("Message").fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByLabel("Message")).toHaveValue("");
}

/** Waits until no turn runs. */
export async function expectIdle(page: Page): Promise<void> {
  await expect(page.getByRole("button", { name: "Stop" })).toBeHidden();
}

/** Takes out what the browser itself reports of each connection that failed while the helper was away. */
export function dropLostConnections(problems: string[]): void {
  const others = problems.filter(problem => !/ERR_(CONNECTION_|SOCKET_NOT_CONNECTED)/.test(problem));
  problems.length = 0;
  problems.push(...others);
}
