import { parentPort } from "node:worker_threads";
import { fakeHelperPort } from "./port.ts";
import { startFakeHelper } from "./server.ts";
import { startPath } from "./signIns.ts";

// The ports can be given as arguments: the interface, the artefacts, and where the hostile page tries to send things.
const [port = fakeHelperPort, artefactPort = port + 1, outsidePort = port + 20, previewPages = 0] = process.argv.slice(2).map(Number);
await startFakeHelper({ interface: port, artefacts: artefactPort, outside: outsidePort }, previewPages);

// A browser test runs this file in a thread, and waits for the message.
if (parentPort) parentPort.postMessage("started");
else console.warn(`Sign in to the fake helper at http://127.0.0.1:${port}${startPath}`);
