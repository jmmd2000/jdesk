import { once } from "node:events";
import { createServer } from "node:net";

const firstPort = 20_000;
const portCount = 12_000;
/** More than one worker uses in a run. */
const portsPerWorker = 500;

// Each worker looks in a range of its own, because a port that was found is free until its helper has started.
// The ranges of a run start at a place made from the process that started the workers, so another run starts elsewhere.
let portsTried = process.ppid * 10 + Number(process.env.TEST_PARALLEL_INDEX ?? 0) * portsPerWorker;

/** Linux gives a program that asks for any port one from 32768 up, so a lower one is still free when the helper starts. */
export async function findFreePort(): Promise<number> {
  for (;;) {
    const port = firstPort + (portsTried % portCount);
    portsTried += 1;
    const server = createServer().listen(port, "127.0.0.1");
    try {
      await once(server, "listening");
    } catch {
      continue;
    }
    server.close();
    await once(server, "close");
    return port;
  }
}
