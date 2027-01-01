import { expect, type Page } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { askHelper, test } from "./page";

async function sampleReply(page: Page) {
  return page.getByText("Beacon 8 is steady.", { exact: true }).evaluateHandle(reply => {
    const thread = document.querySelector<HTMLElement>(".scroller");
    if (!thread) throw new Error("Missing chat scroller");
    const frames: { isRunning: boolean; milliseconds: number; top: number; height: number; scroll: number; extent: number; spacing: string; items: string; waiting: string; lanes: string }[] = [];
    let request = 0;
    const start = performance.now();

    const record = (now: number): void => {
      const current = [...thread.querySelectorAll<HTMLElement>(".column > div")].slice(-12);
      const waiting = document.querySelector(".composer section");
      frames.push({
        isRunning: document.querySelector('.composer button[aria-label="Stop"]') !== null,
        milliseconds: Math.round(now - start),
        top: reply.getBoundingClientRect().top,
        height: thread.clientHeight,
        scroll: thread.scrollTop,
        extent: thread.scrollHeight,
        spacing: current.map(item => `${item.classList[0]} ${getComputedStyle(item).marginTop} ${item.offsetTop}`).join(", "),
        items: current.map(item => `${item.classList[0]} ${Math.round(item.getBoundingClientRect().height)}`).join(", "),
        waiting: waiting?.getAttribute("aria-label") ?? "",
        lanes: [...thread.querySelectorAll<HTMLElement>(".lanes li button")].map(button => String(button.getBoundingClientRect().height)).join(", "),
      });
      request = requestAnimationFrame(record);
    };

    request = requestAnimationFrame(record);
    return {
      stop() {
        cancelAnimationFrame(request);
        // The room of the waiting messages is given back once the turn has ended.
        return frames.slice(0, frames.findLastIndex(frame => frame.isRunning) + 1);
      },
    };
  });
}

test("the chat follows new work without shifting down and leaves a reader higher up in place", async ({ page, context }, testInfo) => {
  const reading = await context.newPage();
  const address = `/chat/${chatIDs.replyPosition}`;
  for (const window of [page, reading]) {
    await window.goto(address);
    await expect(window.getByText("Beacon 8 is steady.", { exact: true })).toBeInViewport();
    await window.evaluate(() => document.fonts.ready);
  }
  await reading.locator(".scroller").evaluate(element => (element.scrollTop -= 250));
  await expect(reading.getByRole("button", { name: "Newest" })).toBeVisible();

  const following = await sampleReply(page);
  const scrolled = await sampleReply(reading);
  await page.evaluate(() => new Promise(requestAnimationFrame));
  await askHelper(page, "chat.prompt", { chat_id: chatIDs.replyPosition, text: "Check twenty tide readings." });
  await expect(page.getByRole("button", { name: "Stop" })).toBeVisible();
  await askHelper(page, "chat.prompt", { chat_id: chatIDs.replyPosition, text: "Include the earlier reading.", into_turn: true });
  await expect(page.getByText("Include the earlier reading.", { exact: true }).first()).toBeVisible();
  await expect(page.getByText("Readings complete.", { exact: true })).toBeVisible();
  await expect(reading.getByText("Readings complete.", { exact: true })).toBeAttached();

  const followFrames = await following.evaluate(sample => sample.stop());
  const readFrames = await scrolled.evaluate(sample => sample.stop());
  await testInfo.attach("following-frames", { body: JSON.stringify(followFrames), contentType: "application/json" });
  await testInfo.attach("reading-frames", { body: JSON.stringify(readFrames), contentType: "application/json" });

  for (const frames of [followFrames, readFrames]) expect(frames.length).toBeGreaterThan(20);
  expect(followFrames.at(-1)?.top).toBeLessThan(followFrames[0].top);
  const moves = followFrames.slice(1).map((frame, index) => ({ ...frame, delta: frame.top - followFrames[index].top }));
  expect(moves.filter(frame => frame.delta > 1).map(({ milliseconds, delta, items }) => ({ milliseconds, delta, items }))).toEqual([]);
  expect(readFrames.filter(frame => Math.abs(frame.top - readFrames[0].top) > 1)).toEqual([]);
});
