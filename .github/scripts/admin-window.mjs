// Scans one folder from the real window and reads the list of finds.
const folder = process.argv[2];
let page;
for (let i = 0; i < 300 && !page; i++) {
  page = await fetch("http://127.0.0.1:9333/json").then((r) => r.json()).then((l) => l.find((p) => p.type === "page"), () => null);
  if (!page) await new Promise((r) => setTimeout(r, 200));
}
if (!page) throw new Error("no window");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const waiting = new Map();
ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d.result); };
const ask = async (expression) => {
  const r = await new Promise((done) => {
    waiting.set(++id, done);
    ws.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
  });
  if (r?.exceptionDetails) console.log(r.exceptionDetails.exception?.description);
  return r?.result?.value;
};
const until = async (expression, seconds) => {
  for (let i = 0; i < seconds * 2; i++) {
    if (await ask(expression)) return true;
    await new Promise((r) => setTimeout(r, 500));
  }
  return false;
};
await until(`!!document.querySelector(".nav-item")`, 60);
// The folder dialog belongs to Windows, so the scan is started as the page does after it.
const answer = await ask(`window.__TAURI_INTERNALS__.invoke("scan_virus", { request: { kind: "folder", path: ${JSON.stringify(folder)} } }).then((r) => JSON.stringify(r), (e) => "error: " + e)`);
console.log("scan:", answer);
await ask(`document.querySelectorAll(".nav-item")[4].click()`);
const found = await until(`/EICAR/i.test(document.querySelector("main").innerText)`, 60);
console.log(await ask(`document.querySelector("main").innerText`));
ws.close();
process.exit(found ? 0 : 1);
