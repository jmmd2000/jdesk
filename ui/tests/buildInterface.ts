import { execFileSync } from "node:child_process";
import path from "node:path";

/** Builds the interface once, before the workers start. */
export default function buildInterface(): void {
  execFileSync("pnpm", ["build"], { cwd: path.join(import.meta.dirname, ".."), stdio: ["ignore", "ignore", "inherit"] });
}
