import path from "node:path";
import { expect, type Page } from "@playwright/test";
import { watchProblems } from "../page";
import { expectIdle, startChat, test } from "./page";
import { edits, ends, says, update, wait, writesArtefact, type Step } from "./script";

// The panels and the screens beside a chat, with what the real helper gives them.

test("a changed file is in Changes, with its diff", async ({ page, helper }) => {
  const file = path.join(helper.home, "shed", "tools.md");
  const folder = helper.makeFolder("shed", {
    prompts: { "Add the rake.": [...edits("rake", file, "# Tools\n\n- Spade\n- Hoe\n", "# Tools\n\n- Spade\n- Rake\n- Hoe\n"), says("The rake is in."), ends()] },
  });
  await startChat(page, folder, "Add the rake.");
  await expect(page.getByText("The rake is in.")).toBeVisible();
  await page
    .getByRole("region", { name: "Changes" })
    .getByRole("link", { name: /tools\.md/ })
    .click();
  await expect(page).toHaveURL(/\/changes/);
  await expect(page.locator("tr.added")).toHaveCount(1);
  await expect(page.locator("tr.added")).toContainText("- Rake");
  await expect(page.locator("tr.removed")).toHaveCount(0);
  await page.getByRole("link", { name: "Show in chat" }).click();
  await expect(page).toHaveURL(/\?call=/);
  await expect(page.locator(".scroller").getByText("Edit tools.md")).toBeInViewport();
});

test("an artefact opens with its versions", async ({ page, helper }) => {
  const folder = helper.makeFolder("office", {
    prompts: {
      "Write the report.": [writesArtefact("report.md", "# Report\n\nA first draft."), wait(1_500), writesArtefact("report.md", "# Report\n\n## Results\n\nAll is well."), wait(1_500), ends()],
    },
  });
  await startChat(page, folder, "Write the report.");
  await expectIdle(page);
  await page
    .getByRole("region", { name: "Artefacts" })
    .getByRole("link", { name: /report\.md/ })
    .click();
  const artefact = page.getByRole("article", { name: "report.md" });
  await expect(artefact.getByRole("heading", { name: "Results" })).toBeVisible();
  await artefact.getByRole("list", { name: "Versions" }).getByRole("link", { name: /^1 · / }).click();
  await expect(artefact.getByText("A first draft.")).toBeVisible();
  await expect(artefact.getByText("Older version: 1 of 2")).toBeVisible();

  await page.getByRole("link", { name: "Artefacts" }).click();
  await expect(page.locator("main").getByText("report.md")).toBeVisible();
});

const countingPage = `<!doctype html>
<h1>Tide counter</h1>
<p id="count">0</p>
<script>document.getElementById("count").textContent = "1";</script>`;

test("a page runs its scripts only once they are allowed", async ({ page, helper, problems }) => {
  const folder = helper.makeFolder("studio", { prompts: { "Draw the counter.": [writesArtefact("counter.html", countingPage), wait(1_500), ends()] } });
  await startChat(page, folder, "Draw the counter.");
  await page
    .getByRole("region", { name: "Artefacts" })
    .getByRole("link", { name: /counter\.html/ })
    .click();
  const frame = page.frameLocator("iframe");
  await expect(frame.getByRole("heading", { name: "Tide counter" })).toBeVisible();
  await expect(frame.locator("#count")).toHaveText("0");
  // The browser reports the script that it didn't run.
  expect(problems.filter(problem => !problem.includes("counter") && !/Blocked script execution/.test(problem))).toEqual([]);
  problems.length = 0;

  await page.getByRole("button", { name: "Allow scripts" }).click();
  await expect(frame.locator("#count")).toHaveText("1");
  await page.getByRole("button", { name: "Turn off" }).click();
  await expect(frame.locator("#count")).toHaveText("0");
  problems.length = 0;
  await expectIdle(page);
});

/** The names of the panels in a dock, in order. */
function panelsIn(page: Page, dock: string) {
  return page.getByLabel(dock, { exact: true }).locator("[data-panel] h2");
}

test("a panel that is moved is there after a reload and in another window", async ({ page, context }) => {
  const other = await context.newPage();
  const otherProblems = watchProblems(other);
  await other.goto("/desk");
  await page.goto("/desk");
  await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Changes", "Artefacts", "Note"]);
  await page.getByRole("button", { name: "Move Usage" }).click();
  await page.getByRole("menuitem", { name: "Move to bottom dock" }).click();
  await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
  await expect(panelsIn(other, "Bottom dock")).toHaveText(["Usage"]);
  await page.reload();
  await expect(panelsIn(page, "Bottom dock")).toHaveText(["Usage"]);
  await expect(panelsIn(page, "Right dock")).toHaveText(["Changes", "Artefacts", "Note"]);
  expect(otherProblems).toEqual([]);
});

const quota: Step = {
  notify: {
    method: "quota/status_update",
    params: { pools: [{ poolId: "plan", label: "Plan", state: "available", meters: [{ meterId: "five_hour", label: "Session", usedPercent: 92, window: "PT5H" }] }] },
  },
};

test("the Usage panel has the plan and what the chat used", async ({ page, helper }) => {
  const usage = { inputTokens: 1_200, outputTokens: 340, cachedReadTokens: 5_600, totalTokens: 7_140 };
  const folder = helper.makeFolder("mill", {
    prompts: { "Grind the corn.": [quota, update("usage_update", { used: 50_000, size: 200_000 }), says("It is ground."), { end: { stopReason: "end_turn", usage } }] },
  });
  await startChat(page, folder, "Grind the corn.");
  const panel = page.getByRole("region", { name: "Usage" });
  await expect(panel.getByRole("region", { name: "Claude Code" })).toContainText("5 hours");
  await expect(panel).toContainText("92%");
  await expect(panel).toContainText("25%");
});

test("the limits of Antigravity's plan show without anybody asking for them", async ({ page, helper }) => {
  const limits = "### Quota\n- **Made-up Models**\n  - Weekly Limit Remaining: 71% (resets 2030-01-07 00:42 GMT)";
  helper.writeUsualScript({ prompts: { "/usage": [says(limits), ends()] } });
  await page.reload();
  const plan = page.getByRole("region", { name: "Usage" }).getByRole("region", { name: "Antigravity" });
  await expect(plan).toContainText("29%");
  await expect(page.getByText("No chats yet").first()).toBeVisible();
});

test("the parts that the helper doesn't have are hidden, and their addresses say so", async ({ page, helper }) => {
  const folder = helper.makeFolder("cellar", { prompts: { "Count the jars.": [says("Forty."), ends()] } });
  await startChat(page, folder, "Count the jars.");
  await expectIdle(page);
  await expect(page.getByRole("button", { name: "Refresh chats from outside jdesk" })).toHaveCount(0);
  await expect(panelsIn(page, "Right dock")).toHaveText(["Usage", "Changes", "Artefacts", "Note"]);
  await page.getByRole("button", { name: "Panels", exact: true }).click();
  await expect(page.getByRole("menuitemcheckbox")).toHaveText(["Chats", "Usage", "Changes", "Artefacts", "Note"]);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: /^Model: / }).click();
  await expect(page.getByRole("menu")).toContainText("Claude Code");
  await expect(page.getByRole("menu")).not.toContainText("Codex");
  await page.keyboard.press("Escape");

  await page.getByRole("searchbox", { name: "Find" }).fill("nothing has this name");
  await expect(page.getByText("No matches")).toBeVisible();
  await page.getByRole("button", { name: "Clear" }).click();
  await expect(page.getByRole("link", { name: "Set-up" })).toHaveCount(0);
  for (const address of ["/set-up", "/outside/none"]) {
    await page.goto(address);
    await expect(page.getByText("Not available yet")).toBeVisible();
  }
});
