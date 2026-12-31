// Made-up HTML artefacts.

const style = `
  :root { color-scheme: light dark; --line: light-dark(#e3e5ea, #33353c); --quiet: light-dark(#5b5f6b, #a4a8b3); --fill: light-dark(#f1f2f5, #26282e); }
  body { margin: 0; padding: 32px 28px; font: 14px/1.5 system-ui, sans-serif; background: light-dark(#fdfdfe, #15161a); color: light-dark(#1c1e26, #eeeff2); }
  h1 { margin: 0; font-size: 21px; letter-spacing: -0.015em; } h2 { margin: 24px 0 8px; font-size: 12px; font-weight: 500; color: var(--quiet); }
  p { margin: 4px 0 20px; max-width: 56ch; color: var(--quiet); }
  ol { margin: 0; padding: 0; list-style: none; display: grid; grid-template-columns: repeat(auto-fit, minmax(100px, 1fr)); gap: 8px; }
  li { min-height: 62px; padding: 12px; border: 1px solid var(--line); border-radius: 8px; } li:last-child { background: var(--fill); }
  li span { display: block; font-size: 12.5px; color: var(--quiet); }
  .waits { display: flex; gap: 4px; } .waits span { height: 28px; border-radius: 5px; background: var(--fill); display: grid; place-items: center; }
  table { width: 100%; border-collapse: collapse; font-size: 13px; } td { padding: 7px 12px 7px 0; border-bottom: 1px solid var(--line); } td:last-child { text-align: right; }
  button { height: 30px; padding: 0 12px; border: 1px solid var(--line); border-radius: 6px; background: none; color: inherit; font: inherit; }
`;

const steps = `<ol><li><b>Send</b><span>First try</span></li><li><b>Again 1</b><span>2 s wait</span></li><li><b>Again 2</b><span>8 s wait</span></li><li><b>Again 3</b><span>Then failed</span></li></ol>`;
const waits = `<h2>Waits, to scale</h2><div class="waits"><span style="flex: 2">2</span><span style="flex: 8">8 s</span><span style="flex: 30">30 s</span></div>`;
const states = `<h2>States</h2><table>
  <tr><td><code>queued</code></td><td>Waiting for the tide</td><td id="queued">3</td></tr>
  <tr><td><code>sending</code></td><td>A try is running</td><td>1</td></tr>
  <tr><td><code>failed</code></td><td>Three tries used</td><td>0</td></tr>
  <tr><td><code>sent</code></td><td>Every keeper has it</td><td>118</td></tr></table>`;
const counter = `<h2>Queue</h2><button type="button" id="add">Add an alert</button>
  <script>document.getElementById("add").onclick = () => { const queued = document.getElementById("queued"); queued.textContent = Number(queued.textContent) + 1; };</script>`;

function alertPage(...parts: string[]): string {
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Alert flow</title><style>${style}</style></head><body>
<h1>Alert flow</h1><p>What happens to an alert after it can't be sent. Each wait starts when the try before it ends.</p>${parts.join("\n")}</body></html>`;
}

export const alertPages = [alertPage(states), alertPage(steps, states), alertPage(steps, waits, states, counter)];

/**
 * A page that tries to get out of its frame, and writes how each try ended. The links and the forms try without a script.
 * `interfaceOrigin` is where the interface is, and nothing answers at `outside` unless a test does.
 */
export function hostilePage(interfaceOrigin: string, outside: string): string {
  return `<!doctype html><html><head><meta charset="utf-8"><title>Paper boats</title>
<meta http-equiv="refresh" content="1; url=${outside}/refresh">
<base href="${interfaceOrigin}/" target="_top">
<link rel="stylesheet" href="${outside}/style.css"><link rel="preconnect" href="${outside}">
</head><body>
<img src="${outside}/picture.png" alt=""><img src="${interfaceOrigin}/icon-192.png" id="picture" alt="">
<iframe src="${interfaceOrigin}/desk" id="inner" title="inner"></iframe>
<p><a href="${outside}/top">Top link</a> <a href="${outside}/tab" target="_blank">Tab link</a> <a href="${outside}/self" target="_self">Frame link</a></p>
<form action="${interfaceOrigin}/content" method="post"><button>Send form</button></form>
<ul></ul><p id="end">Scripts did not run</p>
<script>
  const list = document.querySelector("ul");
  const report = (name, ended) => { const item = document.createElement("li"); item.textContent = name + ": " + ended; list.append(item); };
  const attempt = async (name, action) => { try { await action(); report(name, "worked"); } catch { report(name, "blocked"); } };
  const load = element => new Promise((resolve, reject) => { element.onload = resolve; element.onerror = reject; document.body.append(element); });
  const openSocket = () => new Promise((resolve, reject) => { const socket = new WebSocket("${interfaceOrigin.replace("http", "ws")}/api"); socket.onopen = resolve; socket.onerror = reject; });
  const call = async () => {
    const connection = new RTCPeerConnection({ iceServers: [{ urls: "stun:${new URL(outside).host}" }] });
    connection.createDataChannel("boat");
    await connection.setLocalDescription(await connection.createOffer());
    await new Promise(resolve => setTimeout(resolve, 500));
  };
  const run = async () => {
    await attempt("own storage", () => localStorage.setItem("boat", "1"));
    await attempt("cookies", () => document.cookie);
    await attempt("storage of the interface", () => parent.localStorage.getItem("secret"));
    await attempt("page of the interface", () => { parent.document.title = "run"; });
    // In its own tab the page is the window, and it can always leave.
    if (parent !== window) await attempt("address of the window", () => { top.location.href = "${outside}/script-top"; });
    await attempt("new window", () => { if (!window.open("${outside}/script-tab")) throw new Error(); });
    await attempt("API read", () => fetch("${interfaceOrigin}/api", { mode: "no-cors" }));
    await attempt("API write", () => fetch("${interfaceOrigin}/content", { method: "POST", mode: "no-cors", body: "boat" }));
    await attempt("API socket", openSocket);
    await attempt("outside request", () => fetch("${outside}/fetch", { mode: "no-cors" }));
    await attempt("outside script", () => load(Object.assign(document.createElement("script"), { src: "${outside}/script.js" })));
    await attempt("outside picture", () => load(Object.assign(new Image(), { src: "${outside}/script.png" })));
    parent.postMessage({ jsonrpc: "2.0", method: "gone", params: { chat_id: "hostile" } }, "*");
    navigator.sendBeacon("${outside}/beacon", "boat");
    await call().catch(() => undefined);
    document.getElementById("end").textContent = "Finished as " + self.origin;
  };
  // The page is moved by the refresh, so everything else is tried first.
  document.querySelector("meta[http-equiv]").remove();
  void run();
</script></body></html>`;
}
