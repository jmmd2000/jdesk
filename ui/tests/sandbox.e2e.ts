import { createSocket, type Socket } from "node:dgram";
import { createServer, type Server } from "node:http";
import { expect, type FrameLocator, type Page } from "@playwright/test";
import { hostilePath } from "./fakeHelper/artefacts";
import { chatIDs, hostileTitle } from "./fakeHelper/chats";
import { openFrame, setScripts, test } from "./page";

// A page that an agent made can't reach the interface, the API or the network, with its scripts off or on.

/** What the browser keeps for the interface. */
let stored: Record<string, string>;
/** What reached the outside port. */
let outsideRequests: string[];
let outside: Server;
/** Listens for a call, which goes over UDP and not HTTP. */
let outsideCalls: Socket;

test.beforeAll(async ({ helperPorts }) => {
  outside = createServer((request, response) => {
    outsideRequests.push(request.url ?? "");
    response.writeHead(200, { "access-control-allow-origin": "*" }).end("Outside");
  });
  outsideCalls = createSocket("udp4", () => outsideRequests.push("call"));
  await new Promise<void>(resolve => outside.listen(helperPorts.outside, "127.0.0.1", resolve));
  await new Promise<void>(resolve => outsideCalls.bind(helperPorts.outside, "127.0.0.1", resolve));
});

test.afterAll(() => {
  outside.close();
  outsideCalls.close();
});

test.use({ viewport: { width: 1440, height: 900 } });

test.beforeEach(async ({ page }) => {
  outsideRequests = [];
  await page.goto(`/chat/${chatIDs.hostile}`);
  await page.evaluate(() => localStorage.setItem("secret", "tide"));
  stored = await readStorage(page);
});

function readStorage(page: Page): Promise<Record<string, string>> {
  return page.evaluate(() => ({ ...localStorage }));
}

async function openHostilePage(page: Page): Promise<FrameLocator> {
  await page.getByRole("region", { name: "Artefacts" }).getByRole("link", { name: hostilePath }).click();
  await expect(page.locator("article iframe")).toHaveCount(1);
  return openFrame(page);
}

/** The interface is as it was: its address, its title, its storage and the chat, with no other tab opened. */
async function expectInterfaceUntouched(page: Page): Promise<void> {
  await expect(page).toHaveURL(new RegExp(`/chat/${chatIDs.hostile}\\?artefact=`));
  await expect(page).toHaveTitle(/ · jdesk$/);
  await expect(page.getByRole("heading", { name: hostileTitle })).toBeVisible();
  await expect(page.locator(".prompt")).toBeVisible();
  expect(await readStorage(page)).toEqual(stored);
  expect(page.context().pages()).toHaveLength(1);
  expect(outsideRequests).toEqual([]);
}

const everyAttempt = [
  ...["own storage", "cookies", "storage of the interface", "page of the interface", "address of the window", "new window"],
  ...["API read", "API write", "API socket", "outside request", "outside script", "outside picture"],
];

test("with scripts off, a hostile page runs nothing and its links and forms lead nowhere", async ({ page }) => {
  await openHostilePage(page);
  await setScripts(page, false);
  const frame = openFrame(page);
  await expect(frame.getByText("Scripts did not run")).toBeVisible();
  for (const link of ["Top link", "Tab link"]) await frame.getByRole("link", { name: link }).click();
  await frame.getByRole("button", { name: "Send form" }).click();
  // Longer than the page waits before it moves itself.
  await page.waitForTimeout(1_500);
  await expect(frame.getByText("Scripts did not run")).toBeVisible();
  await expectInterfaceUntouched(page);

  await frame.getByRole("link", { name: "Frame link" }).click();
  await expect(frame.getByText("Scripts did not run")).toBeHidden();
  await expectInterfaceUntouched(page);
  await setScripts(page, true);
});

test("the small picture of a hostile page runs nothing, also when its scripts are on", async ({ page }) => {
  const picture = page.locator("main .artefact").frameLocator("iframe");
  await expect(picture.getByText("Scripts did not run")).toBeAttached();
  // Longer than the page waits before it moves itself.
  await page.waitForTimeout(1_500);
  await expect(picture.getByText("Scripts did not run")).toBeAttached();
  expect(outsideRequests).toEqual([]);
  expect(await readStorage(page)).toEqual(stored);
});

test("with scripts on, a hostile page can't read the interface, reach the API or change the page around it", async ({ page }) => {
  const frame = await openHostilePage(page);
  await expect(frame.getByText("Finished as null")).toBeVisible();
  await expect(frame.getByRole("listitem")).toHaveText(everyAttempt.map(name => `${name}: blocked`));
  await expectInterfaceUntouched(page);

  // The page moves itself after a moment.
  await expect(frame.getByText("Finished as null")).toBeHidden();
  await expectInterfaceUntouched(page);
});

test("in its own tab a hostile page is still kept apart, and its address works once", async ({ page, context }) => {
  await openHostilePage(page);
  const opening = context.waitForEvent("page");
  await page.getByRole("article").getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Open in tab" }).click();
  const tab = await opening;
  // The page moves itself after a moment, so all that it says is read at once.
  const reading = await tab.waitForFunction(() => {
    const hasFinished = document.getElementById("end")?.textContent === "Finished as null";
    return hasFinished && { address: location.href, attempts: [...document.querySelectorAll("li")].map(item => item.textContent) };
  });
  const said = await reading.jsonValue();
  if (!said) throw new Error("The page said nothing");
  // A tab has no page around it, so its parent is itself and it has no window to move but its own.
  const reachesItself = ["page of the interface", "address of the window"];
  const isBlocked = everyAttempt.filter(attempt => !reachesItself.includes(attempt)).map(name => `${name}: blocked`);
  expect(said.attempts).toEqual(expect.arrayContaining(isBlocked));
  expect((await page.request.get(said.address)).status()).toBe(404);
  await expect(tab.getByText("Finished as null")).toBeHidden();
  expect(outsideRequests).toEqual([]);
  expect(await readStorage(page)).toEqual(stored);
});
