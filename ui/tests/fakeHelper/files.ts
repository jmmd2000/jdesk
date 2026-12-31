import { homeFolder } from "./agents.ts";

// The files in the made-up folders.

/** HTML that would run a script, as a file's name. */
export const hostileFile = `<img src="x" onerror="document.title='run'">.md`;

const lighthouseFiles = [
  "README.md",
  "package.json",
  "config/bell.toml",
  "docs/keeper.md",
  "docs/night log.md",
  "src/alerts/queue.ts",
  "src/alerts/schedule.ts",
  "src/alerts/sender.test.ts",
  "src/alerts/sender.ts",
  "src/alerts/tideTable.ts",
  "src/export/columns.ts",
  "src/export/stations.ts",
  "src/export/writer.ts",
];

const filesByFolder: Record<string, string[]> = {
  [`${homeFolder}/lighthouse`]: lighthouseFiles,
  [`${homeFolder}/orchard`]: ["data/baskets.csv", "scripts/count-baskets.js"],
  [`${homeFolder}/paper-boats`]: [hostileFile, "folds/crane.json", "folds/boat.json"],
};

export function listFiles(folder: string): string[] {
  return filesByFolder[folder] ?? [];
}
