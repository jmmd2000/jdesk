import { writeFileSync } from "node:fs";
import path from "node:path";
import { expect } from "@playwright/test";
import { clickAnswer, expectNoSidewaysScroll } from "../page";
import { expectIdle, send, sendFirstPrompt, startChat, test } from "./page";
import { asksQuestion, asksToRun, ends, says, types, update, wait } from "./script";

// Chats in the real helper, whose agent does what a script says.

test("a chat starts, its reply arrives word by word, and it is in the list", async ({ page, helper }) => {
  await expect(page.getByText("No chats yet").first()).toBeVisible();
  const folder = helper.makeFolder("harbour", { prompts: { "Check the lamps.": [...types("Every lamp is **lit** and the last one was trimmed.", 200), ends()] } });
  await startChat(page, folder, "Check the lamps.");
  await expect(page.getByText("Every lamp is", { exact: false })).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop" })).toBeVisible();
  await expect(page.getByText("Every lamp is lit and the last one was trimmed.")).toBeVisible();
  await expectIdle(page);

  const link = page.getByRole("region", { name: "Chats" }).getByRole("link");
  await expect(link).toHaveCount(1);
  await page.reload();
  await expect(link).toHaveCount(1);
  await link.click();
  await expect(page.getByText("Every lamp is lit and the last one was trimmed.")).toBeVisible();
  await expectNoSidewaysScroll(page);
});

test("an agent starts while its message is typed, and not when the box is only opened", async ({ page, helper }) => {
  const folder = helper.makeFolder("bakery", { prompts: { "Light the oven.": [says("It is lit."), ends()], "And the other?": [says("That too."), ends()] } });
  await page.getByRole("button", { name: "New chat" }).click();
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type(folder);
  await page.keyboard.press("Enter");
  await page.getByLabel("Message").focus();
  await page.waitForTimeout(500);
  const agentsInFolder = () => helper.listProcessesIn(folder).length;
  expect(agentsInFolder()).toBe(0);

  await page.keyboard.type("Light the");
  await expect.poll(agentsInFolder).toBe(1);
  await expect(page.getByText("No chats yet").first()).toBeVisible();
  // Another mode needs another agent, and the first one goes.
  await page.getByRole("button", { name: /^Mode:/ }).click();
  await page.getByRole("menuitemradio", { name: /^Plan/ }).click();
  await page.getByLabel("Message").fill("Light the oven.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("It is lit.")).toBeVisible();
  await expectIdle(page);
  await expect(page.getByRole("button", { name: /^Mode: Plan/ })).toBeVisible();
  await expect(page.getByRole("region", { name: "Chats" }).getByRole("link")).toHaveCount(1);
  await expect.poll(agentsInFolder).toBe(1);
});

test("a folder that would run something is asked about, and starts nothing after a no", async ({ page, helper }) => {
  const folder = helper.makeFolder("orchard", { prompts: { "Count the baskets.": [says("There are nine."), ends()] } });
  writeFileSync(path.join(folder, ".mcp.json"), JSON.stringify({ mcpServers: { weather: { command: "orchard-weather", args: ["--station", "4"] } } }));
  await sendFirstPrompt(page, folder, "Count the baskets.");
  const question = page.getByRole("region", { name: /^Trust / });
  await expect(question).toContainText("orchard-weather --station 4");
  await clickAnswer(question.getByRole("button", { name: "Cancel" }));
  await expect(question).toBeHidden();
  await expect(page.getByText("No chats yet").first()).toBeVisible();

  await page.getByRole("button", { name: "Send" }).click();
  await clickAnswer(question.getByRole("button", { name: "Trust" }));
  await expect(page.getByText("There are nine.")).toBeVisible();
  await expectIdle(page);
});

test("an approval is answered with a key, and a question with its form", async ({ page, helper }) => {
  const form = { type: "object", properties: { wall: { type: "string", title: "Wall", enum: ["North wall", "South wall"] } } };
  const folder = helper.makeFolder("garden", {
    prompts: {
      "Water the beds.": [says("I need to open the valve."), ...asksToRun("valve", "open-valve --bed 3"), ends()],
      "Prune the pears.": [asksQuestion("Which wall?", form), ends()],
    },
  });
  await startChat(page, folder, "Water the beds.");
  const approval = page.getByRole("region", { name: "Claude Code wants to run a command" });
  await expect(approval).toContainText("open-valve --bed 3");
  await page.keyboard.press("Escape");
  await expect(async () => {
    await page.keyboard.press("y");
    await expect(approval).toBeHidden({ timeout: 200 });
  }).toPass();
  await expect(page.getByText('"optionId":"yes"', { exact: false })).toBeVisible();
  await expectIdle(page);

  await send(page, "Prune the pears.");
  await page.getByRole("radio", { name: "South wall" }).check();
  await clickAnswer(page.getByRole("button", { name: "Answer" }));
  await expect(page.getByText('"wall":"South wall"', { exact: false })).toBeVisible();
  await expectIdle(page);
});

test("a question that Antigravity asks waits after its turn, and its answer goes on with the chat", async ({ page, helper }) => {
  const args = { questions: [{ question: "Which bed comes first?", options: ["North", "(Recommended) South"], is_multi_select: false }] };
  const asks = update("tool_call", { toolCallId: "ask", name: "ask_question", args, title: "Run ask_question", kind: "other", status: "pending" });
  const folder = helper.makeFolder("allotment", {
    prompts: { "Plan the beds.": [asks, says("North or South?"), ends()], "Which bed comes first? South": [says("I start in the south."), ends()] },
  });
  await startChat(page, folder, "Plan the beds.", "Antigravity");
  await expect(page.getByText("North or South?")).toBeVisible();
  await expect(page).toHaveTitle(/^\(1\) /);
  await expect(page.getByText("Run ask_question")).toHaveCount(0);
  await page.reload();
  await page.getByRole("radio", { name: "(Recommended) South" }).check();
  await clickAnswer(page.getByRole("button", { name: "Answer" }));
  await expect(page.getByText("I start in the south.")).toBeVisible();
  await expect(page.getByRole("radio")).toHaveCount(0);
  await expect(page.locator(".prompt")).toHaveCount(1);
  await expect(page.locator("main").getByText("South", { exact: true })).toBeVisible();
  await expectIdle(page);
  await expect(page).not.toHaveTitle(/^\(/);
});

test("a message waits while a turn runs, is held when the turn is stopped, and is sent by hand", async ({ page, helper }) => {
  const folder = helper.makeFolder("pier", {
    prompts: { "Watch the tide.": [says("Watching."), "wait_for_cancel", ends("cancelled")], "Ring the bell.": [says("The bell rang."), ends()] },
  });
  await startChat(page, folder, "Watch the tide.");
  await expect(page.getByText("Watching.")).toBeVisible();
  await send(page, "Ring the bell.");
  await expect(page.getByRole("region", { name: "Waiting to send" })).toContainText("Ring the bell.");
  await page.getByRole("button", { name: "Stop" }).click();
  const held = page.getByRole("region", { name: "Held because the turn was cancelled" });
  await expect(held).toContainText("Ring the bell.");
  await held.getByRole("button", { name: "Send" }).click();
  await expect(held).toBeHidden();
  await expect(page.getByText("The bell rang.")).toBeVisible();
  await expectIdle(page);
});

/** One black pixel. */
const picture = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYGD4DwABBAEAfbLI3wAAAABJRU5ErkJggg==", "base64");

test("a picture and a text file go with a message, and another kind is refused", async ({ page, helper }) => {
  const folder = helper.makeFolder("workshop", { prompts: { "Look at these.": [says("I have looked."), ends()] } });
  await page.goto("/new");
  await page.locator("input[type=file]").setInputFiles([
    { name: "lamp.png", mimeType: "image/png", buffer: picture },
    { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("The wick is short.") },
    { name: "lamp.zip", mimeType: "application/zip", buffer: Buffer.from("PK\u0003\u0004\u0000") },
  ]);
  await expect(page.getByRole("alert")).toHaveText(/^lamp\.zip /);
  await page.getByRole("button", { name: /^Folder/ }).click();
  await page.keyboard.type(folder);
  await page.keyboard.press("Enter");
  await page.getByLabel("Message").fill("Look at these.");
  await page.getByRole("button", { name: "Send" }).click();
  const sent = page.locator(".prompt").last();
  await expect(sent.getByRole("listitem")).toHaveCount(2);
  await expect.poll(() => sent.getByRole("img", { name: "lamp.png" }).evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(1);
  await expect(page.getByText("I have looked.")).toBeVisible();
  await expectIdle(page);
});

test("a helper that crashes in a turn comes back with the turn cut short, and the next message goes on", async ({ page, helper, problems }) => {
  const folder = helper.makeFolder("tower", {
    prompts: { "Wind the clock.": [says("Winding."), wait(60_000), ends()], "Go on.": [says("It is wound."), ends()] },
  });
  await startChat(page, folder, "Wind the clock.");
  await expect(page.getByText("Winding.")).toBeVisible();
  // The text is saved about four times a second.
  await page.waitForTimeout(600);
  await helper.crashAndStart();
  await expect(page.getByText(/cut short/i)).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText("Winding.")).toBeVisible();
  await expectIdle(page);
  await send(page, "Go on.");
  await expect(page.getByText("It is wound.")).toBeVisible();
  await expectIdle(page);
  // The browser itself reports each connection that failed while the helper was away.
  const others = problems.filter(problem => !problem.includes("ERR_CONNECTION_"));
  problems.length = 0;
  problems.push(...others);
});

test("a message whose reply was lost with the connection is taken once", async ({ page, helper }) => {
  const folder = helper.makeFolder("dock", { prompts: { "Tie the rope.": [says("It is tied."), ends()] } });
  // The first reply to the start of a chat is lost, with the connection.
  let isLost = false;
  await page.routeWebSocket(/\/api$/, socket => {
    const server = socket.connectToServer();
    let startID: number | undefined;
    let isClosed = false;
    socket.onMessage(message => {
      if (isClosed) return;
      const request = JSON.parse(String(message));
      if (request.method === "chat.start") startID = request.id;
      server.send(message);
    });
    server.onMessage(message => {
      if (isClosed) return;
      if (!isLost && startID !== undefined && JSON.parse(String(message)).id === startID) {
        isLost = true;
        isClosed = true;
        void socket.close();
        void server.close();
        return;
      }
      socket.send(message);
    });
  });
  await page.reload();
  await sendFirstPrompt(page, folder, "Tie the rope.");
  await expect(page.getByRole("alert")).toContainText("May not have been sent.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page).toHaveURL(/\/chat\//);
  await expect(page.getByText("It is tied.")).toHaveCount(1);
  await expect(page.locator(".prompt")).toHaveCount(1);
  await expectIdle(page);
  await expect(page.getByRole("region", { name: "Chats" }).getByRole("link")).toHaveCount(1);
});
