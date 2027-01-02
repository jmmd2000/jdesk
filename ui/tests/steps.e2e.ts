import { expect } from "@playwright/test";
import { chatIDs } from "./fakeHelper/chats";
import { test } from "./page";

test("a step reads its text on demand and shows printed HTML as text", async ({ page }) => {
  const calls: boolean[] = [];
  const literal = "<img src='/unused' alt='Printed markup'>";
  const command = "printf '%s\n' pears\nprintf '%s\n' apples";
  await page.route("**/tool-calls/**", async route => {
    const all = new URL(route.request().url()).searchParams.has("all");
    calls.push(all);
    await route.fulfill({ json: { input: command, output: all ? `First line\n${literal}` : literal, has_more: !all } });
  });
  await page.goto(`/chat/${chatIDs.tideAlerts}`);
  const group = page.getByRole("button", { name: /ran.*command/i }).first();
  await group.click();
  await expect(page.getByText("Read sender.ts")).toBeVisible();
  await expect(page.getByRole("button", { name: /Read sender\.ts/ })).toHaveCount(0);
  await expect(page.getByText("Not kept")).toHaveCount(0);
  const step = page.getByRole("button", { name: /^npm test -- alerts/ }).first();
  await expect(step).toHaveAttribute("aria-expanded", "false");
  expect(calls).toEqual([]);

  await step.press("Enter");
  await expect(step).toHaveAttribute("aria-expanded", "true");
  const details = page.getByRole("group", { name: "Step details" });
  const input = details.getByRole("region", { name: "Command" }).locator("pre");
  await expect(input).toBeVisible();
  expect(await input.textContent()).toBe(command);
  const output = details.getByRole("region", { name: "Output" });
  await expect(output.locator("pre")).toHaveText(literal);
  await expect(output.locator("img")).toHaveCount(0);
  expect(calls).toEqual([false]);

  await output.getByRole("button", { name: "Show all" }).click();
  await expect(output.locator("pre")).toContainText("First line");
  expect(calls).toEqual([false, true]);
  await step.press("Enter");
  await expect(output).toHaveCount(0);
});
