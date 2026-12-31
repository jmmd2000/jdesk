import type { ClientRequest, IncomingMessage } from "node:http";
import type { ProxyOptions } from "vite";

/** Reads the address of the helper that `pnpm dev` talks to, such as `http://127.0.0.1:4821`. */
export function readHelperOrigin(address: string): string {
  const url = URL.parse(address);
  if (url?.protocol !== "http:" || url.origin !== address.replace(/\/$/, "")) throw new Error(`JDESK_HELPER is "${address}", but it must be an address such as http://127.0.0.1:4821`);
  return url.origin;
}

/**
 * Passes the helper's own paths on to it. The helper answers only on its own address, so the request gets that address as its `Host`. A page
 * of the development server gets it as its `Origin` too. A page from anywhere else keeps its own, and the helper turns it away.
 */
export function helperProxy(helperOrigin: string, developmentPort: number): Record<string, ProxyOptions> {
  const developmentOrigins = [`http://localhost:${developmentPort}`, `http://127.0.0.1:${developmentPort}`];
  const setOrigin = (outgoing: ClientRequest, { headers }: IncomingMessage) => {
    if (developmentOrigins.includes(headers.origin ?? "")) outgoing.setHeader("origin", helperOrigin);
  };
  const options: ProxyOptions = {
    target: helperOrigin,
    changeOrigin: true,
    configure: proxy => {
      proxy.on("proxyReq", setOrigin);
      proxy.on("proxyReqWs", setOrigin);
    },
  };
  return { "/api": { ...options, ws: true }, "/start": options, "/content": options };
}
