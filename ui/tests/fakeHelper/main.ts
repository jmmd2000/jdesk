import { fakeHelperPort } from "./port.ts";
import { startFakeHelper } from "./server.ts";
import { startPath } from "./signIns.ts";

// The port can be given as an argument.
const port = Number(process.argv[2] ?? fakeHelperPort);
startFakeHelper(port);
console.warn(`Sign in to the fake helper at http://127.0.0.1:${port}${startPath}`);
