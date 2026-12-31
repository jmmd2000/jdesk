import type { ToolCallRow } from "../../src/lib/messages/rows.ts";
import { storeBytes } from "./content.ts";

// Made-up changes to files, as unified diffs.

/** The numbers of lines and parts are worked out, so a change is written as its lines only. `start` is the first line's number. */
function diffPart(start: number, text: string): string {
  const lines = text.split("\n");
  const before = lines.filter(line => !line.startsWith("+")).length;
  const after = lines.filter(line => !line.startsWith("-")).length;
  return `@@ -${start},${before} +${start},${after} @@\n${text}\n`;
}

/** HTML and a character that turns the text around, as lines of a file. */
export const hostileLine = `<img src="x" onerror="document.title='run'">`;

/** Longer than the interface draws at once. */
const longStations = Array.from({ length: 1_200 }, (_, index) => `+  { "station": ${index + 1}, "name": "Station ${index + 1}" },`).join("\n");

export const diffs = {
  queueColumns: diffPart(
    8,
    ` export interface QueuedAlert {
   id: string;
   station: number;
   dueAt: number;
+  attempts: number;
+  lastError: string | null;
 }`
  ),
  queueRetry:
    diffPart(
      38,
      `   alert: QueuedAlert,
   error: Error
 ): Promise<void> {
   await releaseLamp(alert.id);
-  if (alert.attempts > 1) return markFailed(alert, error);
+  if (alert.attempts >= maximumAttempts) return markFailed(alert, error);
+  const wait = retryDelays[alert.attempts];
+  return scheduleRetry(alert, wait);
 }
 
 async function markFailed(alert: QueuedAlert, error: Error): Promise<void> {
-  await alerts.update(alert.id, { state: "failed" });
-  log.warn("The alert failed", { id: alert.id });
+  await alerts.update(alert.id, {
+    state: "failed",
+    attempts: maximumAttempts,
+    lastError: error.message,
+    failedAt: Date.now(),
+  });
+  log.warn("The alert failed", {
+    id: alert.id,
+    station: alert.station,
+    attempts: maximumAttempts,
+    error: error.message,
+  });
 }`
    ) +
    diffPart(
      96,
      ` 
+/** Puts an alert back in the queue, to be sent again after the wait. */
+async function scheduleRetry(alert: QueuedAlert, waitSeconds: number): Promise<void> {
+  const dueAt = Date.now() + waitSeconds * 1000;
+  await alerts.update(alert.id, { attempts: alert.attempts + 1, dueAt });
+}
 
 export function startQueue(): void {`
    ),
  sender: diffPart(
    1,
    ` import { alerts } from "./queue";
-import { sleep } from "../time";
 
-async function sendWithRetry(alert: QueuedAlert): Promise<void> {
-  for (let attempt = 0; attempt < 3; attempt++) {
-    if (await ring(alert.station)) return;
-    await sleep(2000);
-  }
-}
-
 export async function sendAlert(alert: QueuedAlert): Promise<void> {
-  await sendWithRetry(alert);
+  await ring(alert.station);
 }`
  ),
  senderTest: `@@ -0,0 +1,11 @@
+import { expect, test } from "vitest";
+import { retryDelays, takeNext } from "./queue";
+
+test("an alert that fails waits longer each time", () => {
+  expect(retryDelays).toEqual([2, 8, 30]);
+});
+
+test("an alert is not taken before it is due", async () => {
+  expect(await takeNext(0)).toBeNull();
+});
+
`,
  writer: diffPart(
    12,
    ` export async function writeReadings(readings: Reading[]): Promise<void> {
-  await writeFile("readings.csv", toRows(readings));
+  for (const [station, own] of groupByStation(readings)) {
+    await writeFile(\`readings-\${station}.csv\`, toRows(own));
+  }
 }`
  ),
  stations: `@@ -0,0 +1,1200 @@\n${longStations}\n`,
  hostile: diffPart(1, ` # Paper boats\n+${hostileLine}\n+Fold \u202eeht\u202c corner.`),
};

/** The change as it goes on a tool call, with its text kept as a content file. */
export function fileDiff(path: string, diff: string): ToolCallRow["diffs"][number] {
  const lines = diff.split("\n");
  return {
    path,
    added: lines.filter(line => line.startsWith("+")).length,
    removed: lines.filter(line => line.startsWith("-")).length,
    diff_hash: storeBytes(Buffer.from(diff)),
  };
}
