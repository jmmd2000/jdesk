import type { ArtefactRow } from "../../src/lib/messages/rows.ts";
import { chatIDs } from "./chats.ts";
import { storeBytes } from "./content.ts";
import { hostileFile } from "./files.ts";
import { alertPages, boastingPage, hostilePage, guidePages } from "./pages.ts";
import { drawTideChart } from "./pictures.ts";
import type { FakeRecord } from "./record.ts";

// Made-up artefacts of every kind.

const minute = 60_000;
const day = 24 * 60 * minute;

interface FakeArtefact {
  chatID: string;
  path: string;
  kind: ArtefactRow["kind"];
  /** Oldest first. `turn` is the ID of the turn that made it, after the chat's own. */
  versions: { content: string | Buffer; age: number; turn: string }[];
}

export const hostilePath = hostileFile.replace(".md", ".html");
export const alertPath = "alert-flow.html";
export const reportPath = "alert-report.md";
export const guidePath = "guide-choices.html";
export const boastingPath = "boasting.html";

const firstReport = `# Alert report

Alerts go out **before** a high tide. This is a first draft.

- The queue has three states
- The waits are not settled
`;

const report = `# Alert report

An alert that can't be sent is sent again three times, then marked \`failed\` with the last error kept.

## Results

| Test | Tries | Result |
| --- | --- | --- |
| Clear night | 1 | Sent |
| Fog | 2 | Sent after 2 seconds |
| No signal | 4 | Failed, error kept |

## Waits

1. Two seconds after the first try
2. Eight seconds after the second
3. Thirty seconds after the third

> A wait starts when the try before it ends.

\`\`\`ts
const waits = [2, 8, 30];
\`\`\`

## Left to do

- [x] Queue and sender
- [ ] A test for a lost connection

![A chart of the night](https://example.com/night.png)
`;

const readings = ["station,hour,height", ...Array.from({ length: 48 }, (_, index) => `${1 + (index % 4)},${index % 24},${(2 + Math.sin(index / 3)).toFixed(2)}`)].join("\r\n");
const sensorLog = Array.from({ length: 60_000 }, (_, index) => `${String(index).padStart(6, "0")} lamp steady, oil ${100 - (index % 100)}`).join("\n");

interface HostileTargets {
  interfaceOrigin: string;
  /** A server that has nothing to do with the helper. */
  outsideOrigin: string;
}

const artefacts = ({ interfaceOrigin, outsideOrigin }: HostileTargets): FakeArtefact[] => [
  {
    ...{ chatID: chatIDs.tideAlerts, path: alertPath, kind: "html" },
    versions: alertPages.map((content, index) => ({ content, age: (80 - index * 18) * minute, turn: "segment-0-turn-0" })),
  },
  {
    ...{ chatID: chatIDs.tideAlerts, path: reportPath, kind: "markdown" },
    versions: [
      { content: firstReport, age: 60 * minute, turn: "segment-0-turn-0" },
      { content: report, age: 5 * minute, turn: "segment-1-turn-0" },
    ],
  },
  {
    ...{ chatID: chatIDs.tideAlerts, path: "charts/high-tide.png", kind: "image" },
    versions: [
      { content: drawTideChart([176, 196, 222]), age: 58 * minute, turn: "segment-0-turn-0" },
      { content: drawTideChart([74, 108, 178]), age: 46 * minute, turn: "segment-0-turn-0" },
    ],
  },
  { chatID: chatIDs.guide, path: "readings.csv", kind: "text", versions: [{ content: readings, age: 100 * minute, turn: "segment-0-turn-0" }] },
  { chatID: chatIDs.planLimit, path: "a-year-of-lamp-readings-with-a-name-that-is-far-too-long-to-fit.log", kind: "text", versions: [{ content: sensorLog, age: 2 * day, turn: "segment-0-turn-1" }] },
  { chatID: chatIDs.planLimit, path: "baskets.zip", kind: "other", versions: [{ content: Buffer.from("PK\u0003\u0004\u0000"), age: 2 * day, turn: "segment-0-turn-1" }] },
  { chatID: chatIDs.hostile, path: hostilePath, kind: "html", versions: [{ content: hostilePage(interfaceOrigin, outsideOrigin), age: 13 * minute, turn: "segment-0-turn-0" }] },
  { chatID: "markdown", path: "lamps.md", kind: "markdown", versions: [{ content: "# Lamps\n\nThe first lamp is brighter.", age: 5 * day, turn: "segment-0-turn-0" }] },
  { chatID: "markdown", path: "empty.txt", kind: "text", versions: [{ content: "", age: 5 * day, turn: "segment-0-turn-0" }] },
  {
    ...{ chatID: chatIDs.guide, path: guidePath, kind: "html" },
    versions: guidePages.map((content, index) => ({ content, age: (90 - index) * minute, turn: "segment-0-turn-0" })),
  },
  { chatID: chatIDs.guide, path: boastingPath, kind: "html", versions: [{ content: boastingPage, age: 95 * minute, turn: "segment-0-turn-0" }] },
  { chatID: chatIDs.archived, path: guidePath, kind: "html", versions: [{ content: guidePages[1], age: 21 * day, turn: "segment-0-turn-0" }] },
];

function schedulePages(count: number): FakeArtefact[] {
  const page = (path: string, content: string): FakeArtefact => ({
    chatID: chatIDs.guide,
    path,
    kind: "html",
    versions: [{ content, age: 3 * minute, turn: "segment-0-turn-0" }],
  });
  const staticPages = Array.from({ length: count }, (_, number) =>
    page(
      `schedule-${number + 1}.html`,
      `<!doctype html><meta charset="utf-8"><style>:root{color-scheme:light dark}body{font:20px system-ui;padding:20px}</style><h1>Tide schedule</h1><p style="font-weight: 500;">West pier opens at six.</p><p>Schedule ${number + 1}</p>`
    )
  );
  if (count === 0) return staticPages;
  return [...staticPages, page("script-only.html", `<!doctype html><title>Tides</title><div id="schedule"></div><script>document.getElementById("schedule").textContent="The tide is in."</script>`)];
}

export function fillArtefacts(record: FakeRecord, now: number, targets: HostileTargets, previewPages = 0): void {
  [...artefacts(targets), ...schedulePages(previewPages)].forEach(({ chatID, path, kind, versions }, index) => {
    const id = `artefact-${index}`;
    record.save({ table: "artefact", row: { id, chat_id: chatID, path, kind, scripts_allowed: true, answers: null, sent_answers: null, created_at: now - versions[0].age } });
    versions.forEach(({ content, age, turn }, versionIndex) => {
      const bytes = Buffer.from(content);
      record.save({
        table: "artefact_version",
        row: {
          ...{ id: `${id}-${versionIndex + 1}`, artefact_id: id, turn_id: `${chatID}-${turn}`, position: versionIndex + 1 },
          ...{ content_hash: storeBytes(bytes), size: bytes.length, seen_at: now - age },
        },
      });
    });
  });
}
