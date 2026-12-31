import { fakeHelperPort } from "./port.ts";
import { startFakeHelper } from "./server.ts";

// The port can be given as an argument.
const port = Number(process.argv[2] ?? fakeHelperPort);
startFakeHelper(port);
console.warn(`The fake helper is on http://127.0.0.1:${port}`);
