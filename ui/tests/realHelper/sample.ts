import path from "node:path";
import { asksQuestion, asksToRun, call, edits, ends, says, types, update, wait, writesArtefact, type Script, type Step } from "./script.ts";

// A script with something for each part of the interface, to look at it with the real helper.

const minute = 60_000;

/** Names the chat. An agent does this once it knows what the chat is about. */
function names(title: string): Step {
  return update("session_info_update", { title });
}

/** The figures of a plan, as an agent reports them. */
export function reportsPlan(meters: { id: string; label: string; percent: number; window: string; minutesLeft: number }[]): Step {
  const list = meters.map(({ id, label, percent, window, minutesLeft }) => ({
    ...{ meterId: id, label, usedPercent: percent, window },
    resetsAt: new Date(Date.now() + minutesLeft * minute).toISOString(),
  }));
  return { notify: { method: "quota/status_update", params: { pools: [{ poolId: "plan", label: "Plan", state: "available", meters: list }] } } };
}

const plan = reportsPlan([
  { id: "five_hour", label: "5-hour limit", percent: 92, window: "PT5H", minutesLeft: 121 },
  { id: "seven_day", label: "Weekly limit", percent: 64, window: "P7D", minutesLeft: 4 * 24 * 60 },
]);

const queueBefore = `import { readTides } from "./tideTable";

export async function sendAlerts() {
  for (const tide of await readTides()) {
    await send(tide);
  }
}
`;

const queueAfter = `import { readTides } from "./tideTable";

const waits = [2, 8, 30];

export async function sendAlerts() {
  for (const tide of await readTides()) {
    await sendWithRetries(tide, waits);
  }
}
`;

const report = `# Alert report

An alert that can't be sent is sent again three times, then marked \`failed\` with the last error kept.

| Test | Tries | Result |
| --- | --- | --- |
| Clear night | 1 | Sent |
| Fog | 2 | Sent after 2 seconds |
| No signal | 4 | Failed, error kept |
`;

const flowPage = `<!doctype html>
<style>body { font: 16px system-ui; margin: 32px } button { font: inherit; padding: 8px 12px }</style>
<h1>Alert flow</h1>
<p>Queued: <b id="queued">3</b></p>
<button>Add an alert</button>
<script>document.querySelector("button").onclick = () => { const count = document.getElementById("queued"); count.textContent = Number(count.textContent) + 1 }</script>`;

const wallForm = { type: "object", properties: { wall: { type: "string", title: "Wall", enum: ["North wall", "South wall"] } } };

export function sampleScript(folder: string): Script {
  const queueFile = path.join(folder, "src/alerts/queue.ts");
  return {
    commands: [
      { name: "compact", description: "Shorten the chat so far and keep a summary" },
      { name: "review", description: "Review a pull request" },
    ],
    prompts: {
      "Send each tide alert again when it fails.": [
        names("Tide alerts"),
        plan,
        update("usage_update", { used: 152_000, size: 400_000 }),
        ...call("read", { kind: "read", title: "Read queue.ts", locations: [{ path: queueFile }] }, 300),
        ...edits("edit", queueFile, queueBefore, queueAfter),
        writesArtefact("alert-report.md", report),
        writesArtefact("alert-flow.html", flowPage),
        ...types("Each alert is now sent **three more times**, after 2, 8 and 30 seconds.\n\nThe last error is kept with an alert that never went out. The report has the results of the tests.", 60),
        wait(1_500),
        { end: { stopReason: "end_turn", usage: { inputTokens: 84_210, outputTokens: 38_640, cachedReadTokens: 1_912_400, totalTokens: 2_035_250 } } },
      ],
      "Run the tests.": [says("I'll run the tests of the alerts."), ...asksToRun("tests", "pnpm test src/alerts"), ends()],
      "Prune the pears.": [names("Pruning dates"), asksQuestion("Which wall comes first?", wallForm), ends()],
      "Tell me about the harbour.": [names("Harbour guide"), ...types("The harbour has four stations. ".repeat(40), 80), ends()],
      "Watch the tide.": [names("Tide watch"), says("I'll watch the tide until you stop me."), "wait_for_cancel", ends("cancelled")],
    },
  };
}
