import { expect } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { test } from "./page";

test("a reply lost before admission keeps the prompt ID and the newer draft across reload", async ({ page }) => {
  const requests: { text: string; prompt_id: string }[] = [];
  let dropReply: () => void = () => undefined;
  await page.routeWebSocket(/\/api$/, socket => {
    const server = socket.connectToServer();
    socket.onMessage(message => {
      const request = JSON.parse(String(message));
      if (request.method === "chat.history" && requests.length === 0) return;
      if (request.method !== "chat.prompt") {
        server.send(message);
        return;
      }
      requests.push(request.params);
      if (requests.length > 1) server.send(message);
      else {
        dropReply = () => {
          void socket.close();
          void server.close();
        };
      }
    });
  });
  await page.goto(`/chat/${chatIDs.guide}`);
  const box = page.getByLabel("Message", { exact: true });
  const column = page.locator(".scroller .column");
  await expect(column).toHaveCSS("opacity", "0");
  const first = "Measure the water level.";
  const next = "Check the gauge tomorrow.";
  const sent = page.getByText(first, { exact: true });
  const file = { name: "gauge.txt", mimeType: "text/plain", buffer: Buffer.from("The scale starts at zero.") };
  await box.fill(first);
  await page.locator('input[type="file"]').setInputFiles(file);
  await expect(page.getByRole("button", { name: "Remove gauge.txt" })).toBeVisible();
  await page.getByRole("button", { name: "Send", exact: true }).click();
  await expect.poll(() => requests.length).toBe(1);
  await expect(sent).toBeVisible();
  await expect(page.getByText("Sending", { exact: true })).toBeVisible();
  await expect(column).toHaveCSS("opacity", "1");
  await expect(box).toHaveValue("");
  await box.fill(next);
  dropReply();
  await expect(box).toHaveValue(`${first}\n\n${next}`);
  await expect(page.getByRole("button", { name: "Remove gauge.txt" })).toBeVisible();
  await page.reload();
  await expect(box).toHaveValue(`${first}\n\n${next}`);
  await page.getByRole("button", { name: "Send", exact: true }).click();
  await expect.poll(() => requests.map(request => request.prompt_id)).toEqual([requests[0]?.prompt_id, requests[0]?.prompt_id]);
  expect(requests.map(request => request.text)).toEqual([first, first]);
  await expect(box).toHaveValue(next);
  await expect(sent).toHaveCount(1);
});
