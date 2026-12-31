import path from "node:path";
import { buildHelper, RealHelper } from "./helper.ts";
import { sampleScript } from "./sample.ts";

// Starts the real helper with the fake agent, to use the interface by hand. Ctrl+C stops it and removes what it wrote.

buildHelper();
const helper = await RealHelper.start();
const script = sampleScript(path.join(helper.home, "lighthouse"));
const folder = helper.makeFolder("lighthouse", script);

console.warn(`Helper: ${helper.origin}
Start address, for one sign-in: ${helper.makeStartAddress()}
Folder for a new chat: ${folder}
Prompts the agent knows:
${Object.keys(script.prompts)
  .map(prompt => `  ${prompt}`)
  .join("\n")}`);

let isStopping = false;
async function stop(): Promise<void> {
  if (isStopping) return;
  isStopping = true;
  await helper.stop();
  helper.remove();
}
process.on("SIGINT", () => void stop());
process.on("SIGTERM", () => void stop());
