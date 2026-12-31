import { randomBytes } from "node:crypto";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";

// The second port. It serves pages that an agent made, and nothing else: each at an address that works once.

const addressLifetime = 60_000;

interface OfferedPage {
  bytes: Buffer;
  hasScripts: boolean;
  offeredAt: number;
}

/**
 * The policy keeps a page apart from everything, also when it is opened in its own tab:
 * - `sandbox` with no `allow-same-origin` gives it an origin of its own, with no storage and no cookies.
 * - `default-src 'none'` leaves it no network. Styles, and scripts when they are allowed, have to be in the page. So do pictures, fonts and sound.
 */
function pagePolicy(hasScripts: boolean, framedBy: string[]): string {
  return [
    hasScripts ? "sandbox allow-scripts" : "sandbox",
    "default-src 'none'",
    ...(hasScripts ? ["script-src 'unsafe-inline'"] : []),
    ...["style-src 'unsafe-inline'", "img-src data:", "font-src data:", "media-src data:"],
    ...["base-uri 'none'", "form-action 'none'", `frame-ancestors ${framedBy.join(" ")}`],
  ].join("; ");
}

/** `connection-allowlist` closes what the policy can't: WebRTC, name lookups and, in a tab of its own, links. Chrome has it from version 152. */
function pageHeaders(hasScripts: boolean, framedBy: string[]): Record<string, string> {
  return {
    "content-type": "text/html; charset=utf-8",
    "content-security-policy": pagePolicy(hasScripts, framedBy),
    "connection-allowlist": "()",
    "x-content-type-options": "nosniff",
    "referrer-policy": "no-referrer",
    "cache-control": "no-store",
    "cross-origin-resource-policy": "same-origin",
    "x-dns-prefetch-control": "off",
    "permissions-policy": "camera=(), microphone=(), geolocation=(), display-capture=(), clipboard-read=(), clipboard-write=()",
  };
}

export class ArtefactServer {
  private readonly pages = new Map<string, OfferedPage>();
  private readonly host: string;
  private readonly port: number;
  private readonly framedBy: string[];

  /** `framedBy` are the origins of the interface. */
  constructor(port: number, framedBy: string[]) {
    this.port = port;
    this.host = `127.0.0.1:${port}`;
    this.framedBy = framedBy;
  }

  get origin(): string {
    return `http://${this.host}`;
  }

  /** Makes an address that serves the page once, within a minute. */
  offer(bytes: Buffer, hasScripts: boolean): string {
    const token = randomBytes(32).toString("hex");
    this.pages.set(token, { bytes, hasScripts, offeredAt: Date.now() });
    return `${this.origin}/${token}`;
  }

  listen(): Server {
    return createServer((request, response) => this.serve(request, response)).listen(this.port, "127.0.0.1");
  }

  private serve(request: IncomingMessage, response: ServerResponse): void {
    const token = (request.url ?? "").slice(1);
    const page = this.pages.get(token);
    const isAsked = request.method === "GET" && request.headers.host === this.host;
    if (!page || !isAsked) {
      response.writeHead(404).end();
      return;
    }
    this.pages.delete(token);
    if (Date.now() - page.offeredAt > addressLifetime) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, pageHeaders(page.hasScripts, this.framedBy)).end(page.bytes);
  }
}
