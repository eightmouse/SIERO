// Starts a private review build for the checks, on a new data folder in the system's folder for temporary files.
// The review build's own data folder, where I test by hand, is never opened or moved.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

export const exe = resolve(process.argv[2]);
assert(existsSync(join(dirname(exe), "review.json")), "Not a review build");
// An older build doesn't know the setting and would use its usual folder, so it is never started.
assert(readFileSync(exe).includes("SIERO_CHECK_DATA"), "This build can't use a data folder of its own. Build it again");
export const temp = mkdtempSync(join(tmpdir(), "siero-check-"));
export const data = join(temp, "data"), file = join(data, "user.sqlite");
mkdirSync(data);
// Whoever reads the output may stop early. The check still has to end its apps.
for (const out of [process.stdout, process.stderr]) out.on("error", () => {});
const MINE = ["user.sqlite", "user.sqlite-wal", "user.sqlite-shm", "backups"];
export const hash = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
export const wait = (ms) => new Promise((done) => setTimeout(done, ms));

/** Every app started here, with its end. */
const started = [];
/** One running copy of the app, driven through its own page. */
export async function start(port, web = port) {
  const app = spawn(exe, [], { stdio: "ignore", env: { ...process.env, SIERO_QUALIFICATION_DIR: undefined, SIERO_CHECK_DATA: data,
    WEBVIEW2_USER_DATA_FOLDER: join(temp, `web${web}`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` } });
  const exited = once(app, "exit");
  started.push({ app, exited });
  let page;
  for (let i = 0; i < 150 && !page; i++) {
    await wait(200);
    page = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json()).then((l) => l.find((p) => p.type === "page" && p.url.startsWith("http://tauri.localhost")), () => null);
  }
  assert(page, "The window did not open");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await once(socket, "open");
  const waiting = new Map(), errors = [];
  let id = 0;
  socket.addEventListener("message", (e) => {
    const m = JSON.parse(e.data);
    if (m.method === "Runtime.exceptionThrown") { const d = m.params.exceptionDetails; errors.push([d.text, d.exception?.description, `${d.url ?? ""}:${d.lineNumber}:${d.columnNumber}`].filter(Boolean).join(" ")); }
    waiting.get(m.id)?.(m); waiting.delete(m.id);
  });
  // Without this a check would wait for an answer that never comes, and end without a word.
  socket.addEventListener("close", () => { for (const done of waiting.values()) done({ gone: true }); waiting.clear(); });
  const send = (method, params = {}) => new Promise((done) => { waiting.set(++id, done); socket.send(JSON.stringify({ id, method, params })); });
  await send("Runtime.enable");
  const run = async (expression) => {
    const { result, gone } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    assert(!gone, `The app closed by itself (exit code ${app.exitCode})`);
    assert(!result.exceptionDetails, result.exceptionDetails?.exception?.description ?? result.exceptionDetails?.text);
    return result.result.value;
  };
  for (let i = 0; i < 50 && !(await run("!!window.__TAURI_INTERNALS__ && !!document.querySelector('.nav button')")); i++) await wait(100);
  // A stopped build can leave an empty style sheet behind that the next one packs. Everything still works then, but nothing has a design.
  if (!(await run("[...document.styleSheets].some((s) => s.href && s.cssRules.length > 100)"))) assert.fail("The window has no design: its style sheet is missing or empty");
  /** The answer, or { code } for a refusal. */
  const call = (name, args = {}) => run(`__TAURI_INTERNALS__.invoke(${JSON.stringify("inventory_" + name)}, ${JSON.stringify(args)}).catch(e => e)`);
  const stop = async (kill) => {
    if (kill) app.kill();
    else await run("__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'main' }).catch(() => {}), 0").catch(() => {});
    if (!(await Promise.race([exited.then(() => true), wait(5000)]))) { app.kill(); await exited; }
    socket.close();
  };
  const picture = async (name) => {
    if (!process.argv[3]) return;
    const { result } = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(process.argv[3], `${name}.png`), Buffer.from(result.data, "base64"));
  };
  return { call, run, send, stop, errors, picture, status: () => run("__TAURI_INTERNALS__.invoke('status')") };
}

export const clear = () => { for (const n of MINE) rmSync(join(data, n), { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); };
export const passed = (text) => console.log("ok  " + text);
/** Runs a check on the empty data folder, ends every app it started and removes the folder. */
export async function onEmptyData(check) {
  // Said at once: a problem while cleaning up must not hide it.
  try { await check().catch((e) => { console.error(e); process.exitCode = 1; }); } finally {
    // An app that is still open holds the files.
    for (const { app } of started) if (app.exitCode === null && app.signalCode === null) app.kill();
    await Promise.all(started.map((s) => s.exited));
    await wait(500);
    try { rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch { console.log("left behind: " + temp); }
  }
}
