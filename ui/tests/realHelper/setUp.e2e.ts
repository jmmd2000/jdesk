import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect } from "@playwright/test";
import { test } from "./page";

// The set-up check, with the real helper and a made-up home folder.

test("the set-up check names what each agent has and lacks", async ({ page, helper }) => {
  const write = (file: string, text: string) => {
    const full = path.join(helper.home, file);
    mkdirSync(path.dirname(full), { recursive: true });
    writeFileSync(full, text);
  };
  write(".claude/CLAUDE.md", "Coil every rope.");
  write(".codex/AGENTS.md", "Leave the ropes.");
  write(".claude/skills/fold-boat/SKILL.md", "Made up.");
  write(".agents/skills/fold-boat/SKILL.md", "Made up.");
  write(".claude.json", JSON.stringify({ mcpServers: { tides: { command: "tides", env: { TIDE_TOKEN: "made-up-secret" } } } }));
  write(".codex/rules/own.rules", `prefix_rule(pattern=["git", "push"], decision="prompt")`);

  await page.getByRole("link", { name: "Set-up" }).click();
  const differences = page.getByRole("region", { name: "Differences" });
  await expect(differences.getByRole("listitem")).toHaveText([
    /Instructions\s+Missing in Antigravity/,
    /Instructions\s+Different in Codex/,
    /Push guard\s+Missing in Claude Code and Antigravity/,
    /tides\s+MCP server\s+Missing in Codex and Antigravity/,
  ]);
  await expect(page.getByRole("table", { name: "MCP servers" }).getByRole("row", { name: /tides/ })).toContainText("Own config");
  await expect(
    page
      .getByRole("table", { name: "Skills" })
      .getByRole("row", { name: /fold-boat/ })
      .getByRole("img", { name: "Yes" })
  ).toHaveCount(3);
  await expect(page.getByText("made-up-secret")).toHaveCount(0);
});
