import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, readlinkSync, realpathSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { writeFolder, type Script } from "./script.ts";

// Runs `jdesk serve` as a test instance, with the helper's fake agent in place of a real one.

const repo = path.join(import.meta.dirname, "../../..");
const programs = path.join(repo, "target/debug");
const builtInterface = path.join(repo, "ui/build");
/** A helper that starts on a new folder waits for the disk about 50 times, which is slow while other builds write. */
export const startLimit = 60_000;
const usualPath = "/usr/bin:/bin";
/** Stands in for powershell.exe. It keeps each alert that it is given in a file, and the script that keeps the PC awake waits for its end. */
const powerShell = `#!/bin/sh
case "$*" in
  *ToastNotification*) cat >> "$0.alerts"; echo >> "$0.alerts" ;;
  *) cat > /dev/null ;;
esac
`;

/** Builds the helper and its fake agent. It takes a moment when nothing changed. */
export function buildHelper(): void {
  execFileSync("cargo", ["build", "--locked", "--package", "jdesk", "--package", "fake-agent"], { cwd: repo, stdio: ["ignore", "ignore", "inherit"] });
}

const firstPort = 20_000;
const portCount = 12_000;
// Another run of these tests at the same time starts elsewhere.
let portsTried = process.pid * 10;

/** Linux gives a program that asks for any port one from 32768 up, so a lower one is still free when the helper starts. */
async function findFreePort(): Promise<number> {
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

function wait(milliseconds: number): Promise<void> {
  return new Promise(resolve => setTimeout(resolve, milliseconds));
}

function openSessions(parent: string): string {
  return path.join(parent, "open.json");
}

/** A `claude` that lists the sessions of `setOpenSessions`, and a login shell that finds it. */
function writePrograms(parent: string): void {
  const folder = path.join(parent, "programs");
  mkdirSync(folder);
  const bodies = { claude: `cat '${openSessions(parent)}'`, shell: `PATH=${folder}:${usualPath}\nexport PATH\neval "$2"` };
  for (const [name, body] of Object.entries(bodies)) writeFileSync(path.join(folder, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
}

/** A helper with a data folder and ports of its own. */
export class RealHelper {
  /** Holds everything the helper and its chats write. */
  readonly parent: string;
  readonly origin: string;
  private readonly environment: Record<string, string>;
  private process: ChildProcess | null = null;

  private constructor(parent: string, port: number, artefactPort: number) {
    this.parent = parent;
    this.origin = `http://127.0.0.1:${port}`;
    const { XDG_RUNTIME_DIR: runtimeFolder } = process.env;
    this.environment = {
      ...{ JDESK_INSTANCE: "test", JDESK_DATA: this.data, JDESK_PORT: String(port), JDESK_ARTEFACT_PORT: String(artefactPort) },
      ...{ JDESK_INTERFACE: this.interface, JDESK_FAKE_AGENT: path.join(programs, "fake-agent"), JDESK_FAKE_POWERSHELL: this.powerShell },
      ...{ HOME: path.join(parent, "home"), FAKE_AGENT_HOME: path.join(parent, "home"), SHELL: path.join(parent, "programs/shell"), PATH: usualPath },
      // systemd's own instance for the user is found through it.
      ...(runtimeFolder && { XDG_RUNTIME_DIR: runtimeFolder }),
    };
  }

  static async start(): Promise<RealHelper> {
    const parent = realpathSync(mkdtempSync(path.join(tmpdir(), "jdesk-")));
    mkdirSync(path.join(parent, "home"));
    writePrograms(parent);
    symlinkSync(builtInterface, path.join(parent, "interface"));
    writeFileSync(path.join(parent, "powershell"), powerShell, { mode: 0o755 });
    const helper = new RealHelper(parent, await findFreePort(), await findFreePort());
    helper.setOpenSessions([]);
    await helper.run();
    return helper;
  }

  get data(): string {
    return path.join(this.parent, "jdesk_test");
  }

  private get interface(): string {
    return path.join(this.parent, "interface");
  }

  private get powerShell(): string {
    return path.join(this.parent, "powershell");
  }

  /** The folder in which the test's own chats work. */
  get home(): string {
    return path.join(this.parent, "home");
  }

  private async run(): Promise<void> {
    this.process = spawn(path.join(programs, "jdesk"), ["serve"], { env: this.environment, stdio: "ignore" });
    const deadline = Date.now() + startLimit;
    while (!(await this.isHealthy())) {
      if (this.process.exitCode !== null || Date.now() > deadline) throw new Error(`The helper didn't start. ${this.readLog()}`);
      await wait(50);
    }
  }

  private async isHealthy(): Promise<boolean> {
    try {
      return (await fetch(`${this.origin}/health`)).ok;
    } catch {
      return false;
    }
  }

  async stop(): Promise<void> {
    const running = this.process;
    this.process = null;
    if (!running || running.exitCode !== null) return;
    const exit = once(running, "exit");
    running.kill("SIGTERM");
    await exit;
  }

  /** Stops the helper as a crash would, and starts it on the same ports. */
  async crashAndStart(whileDown?: () => Promise<void>): Promise<void> {
    const running = this.process;
    if (running) {
      const exit = once(running, "exit");
      running.kill("SIGKILL");
      await exit;
    }
    await whileDown?.();
    await this.run();
  }

  /** Puts another build of the interface in place, as an update does. No file that the page loads has the name it had. */
  replaceInterface(): void {
    rmSync(this.interface);
    cpSync(builtInterface, this.interface, { recursive: true });
    const immutable = path.join(this.interface, "_app/immutable");
    const script = readdirSync(immutable).find(name => name.endsWith(".js")) ?? "";
    const versionFile = path.join(this.interface, "_app/version.json");
    const { version } = JSON.parse(readFileSync(versionFile, "utf8")) as { version: string };
    renameSync(path.join(immutable, script), path.join(immutable, "bundle.other.js"));
    for (const file of [versionFile, path.join(immutable, "bundle.other.js"), path.join(this.interface, "index.html")]) {
      writeFileSync(file, readFileSync(file, "utf8").replaceAll(version, "other").replaceAll(script, "bundle.other.js"));
    }
  }

  /** Runs `jdesk open`, which prints an address that signs a browser in once. */
  makeStartAddress(): string {
    return execFileSync(path.join(programs, "jdesk"), ["open"], { env: this.environment, encoding: "utf8" }).trim();
  }

  makeFolder(name: string, script: Script): string {
    return writeFolder(this.home, name, script);
  }

  /** A folder with no script of its own. */
  makePlainFolder(name: string): string {
    const folder = path.join(this.home, name);
    mkdirSync(folder, { recursive: true });
    return folder;
  }

  /** What an agent does in a folder with no script of its own. */
  writeUsualScript(script: Script): void {
    writeFolder(this.parent, "home", script);
  }

  /** The Claude sessions that another program has open. No process of a chat has the ID 1. */
  setOpenSessions(ids: string[]): void {
    writeFileSync(openSessions(this.parent), JSON.stringify(ids.map(sessionId => ({ pid: 1, sessionId }))));
  }

  /** How often an agent has read this session without opening it. */
  countReads(sessionID: string): number {
    try {
      const lines = readFileSync(path.join(this.home, "reads.txt"), "utf8").split("\n");
      return lines.filter(line => line === sessionID).length;
    } catch {
      return 0;
    }
  }

  /** The alerts that the helper sent, as the script for Windows gets them. */
  readAlerts(): unknown[] {
    try {
      const lines = readFileSync(`${this.powerShell}.alerts`, "utf8").split("\n");
      return lines.filter(line => line !== "").map(line => JSON.parse(line) as unknown);
    } catch {
      return [];
    }
  }

  readLog(): string {
    try {
      return readFileSync(path.join(this.data, "logs/helper.log"), "utf8");
    } catch {
      return "";
    }
  }

  /** The commands of the processes that work in this helper's folder. An agent that outlives its helper is one. */
  listProcesses(): string[] {
    return this.listProcessesIn(this.parent);
  }

  listProcessesIn(folder: string): string[] {
    return readdirSync("/proc")
      .filter(name => /^\d+$/.test(name))
      .flatMap(id => {
        try {
          const isOwn = readlinkSync(`/proc/${id}/cwd`).startsWith(folder);
          return isOwn ? [readFileSync(`/proc/${id}/cmdline`, "utf8").replaceAll("\0", " ").trim()] : [];
        } catch {
          // It has ended, or it is another user's.
          return [];
        }
      });
  }

  /** The systemd scopes of this helper's chats. Their names start with a hash of the data folder. */
  listScopes(): string[] {
    const hash = createHash("sha256").update(this.data).digest("hex").slice(0, 12);
    const units = execFileSync("systemctl", ["--user", "list-units", "--all", "--plain", "--no-legend", "--full", `jdesk-test-${hash}-*.scope`], { encoding: "utf8" });
    return units
      .split("\n")
      .map(line => line.split(" ")[0])
      .filter(name => name !== "");
  }

  /** Removes everything the helper wrote. */
  remove(): void {
    rmSync(this.parent, { recursive: true, force: true });
  }
}
