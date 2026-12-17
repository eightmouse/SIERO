// Run against the dedicated local SIERO WebView2 instance described in docs/composition-pilot.md.
import assert from "node:assert/strict";
import { once } from "node:events";

const port = Number(process.env.SIERO_TEST_PORT ?? 9487);
const app = process.env.SIERO_DEV_PORT ? `http://localhost:${Number(process.env.SIERO_DEV_PORT)}/` : "http://tauri.localhost/";
const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const matches = pages.filter(p => p.type === "page" && p.url === app);
assert.equal(matches.length, 1, "Expected one local SIERO window");
const url = new URL(matches[0].webSocketDebuggerUrl);
assert.equal(url.host, `127.0.0.1:${port}`);
const socket = new WebSocket(url);
await once(socket, "open");
let id = 0;
const errors = [];
socket.addEventListener("message", e => {
  const { method, params } = JSON.parse(e.data);
  if (method === "Runtime.exceptionThrown") errors.push(params.exceptionDetails.text);
});

async function command(method, params = {}) {
  socket.send(JSON.stringify({ id: ++id, method, params }));
  const signal = AbortSignal.timeout(30000);
  for (;;) {
    const [event] = await once(socket, "message", { signal });
    const reply = JSON.parse(event.data);
    if (reply.id !== id) continue;
    assert(!reply.error, reply.error?.message);
    return reply.result;
  }
}

// Keep all UI assertions inside the actual rendered application.
async function walkthrough() {
  const $ = selector => document.querySelector(selector);
  const check = (ok, message) => { if (!ok) throw Error(message); };
  const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
  async function until(selector) {
    for (let i = 0; i < 100; i++) {
      if ($(selector)) return $(selector);
      await delay(80);
    }
    throw Error("Missing " + selector);
  }
  async function press(selector, label) {
    const button = [...document.querySelectorAll(selector)].find(b => b.textContent.trim() === label);
    check(button && !button.disabled, "Unavailable button " + label);
    button.click();
    await delay(550);
  }
  const tab = label => press(".seg button", label);
  const choose = async raid => {
    await press(".nav button", "Raids");
    (await until('.bs[data-id="' + raid + '"]')).click();
    await delay(150);
  };
  const build = async () => {
    $(".dbody .btn").click();
    await until(".screen.on .t-head");
    await delay(600);
  };

  await until('.bs[data-id="atum-impossible"]');
  await choose("atum-impossible");
  const plan = await until(".ready select");
  plan.value = "auto";
  plan.dispatchEvent(new Event("change", { bubbles: true }));
  await build();
  check($(".tabpane.on .lineup") && $(".inventory"), "Expected generated Party");
  await press(".t-head button", "Details");
  check($(".tabpane.on .lineup"), "Details changed tabs");
  const rows = [...document.querySelectorAll(".stats .st")];
  const value = label => rows.find(r => r.querySelector(".lb").textContent === label)?.querySelector("b").textContent;
  check(value("Character HP") === "not calculated" && value("Character ATK") === "not calculated", "Missing totals");
  check(value("Enmity (estimate)") === "0%", "Lost evaluated zero");
  check(value("Equipment ATK") && value("Max HP modifier") && $(".stats").textContent.includes("Summon auras"), "Incomplete setup");
  check(rows.some(r => r.querySelector("small")?.textContent.includes("Conditional · Full HP")), "Missing condition");
  const atk = value("Equipment ATK");

  await tab("Reasoning");
  const evidence = $(".tabpane.on .evidence");
  check(!$(".stats") && evidence && $(".tabpane.on .report h4")?.textContent.includes("Limitations"), "Missing appraisal");
  for (const kind of ["encounter", "strategy", "skill", "equipment", "summon"]) {
    check(evidence.querySelector('[data-kind="' + kind + '"]'), "Missing " + kind);
  }
  const content = evidence.innerText;
  const count = evidence.querySelectorAll("[data-kind]").length;
  const picks = [...evidence.querySelectorAll("details:not(.equipment)")];
  check(picks.length >= 4 && !evidence.querySelector("details[open]"), "Expected collapsed class and front line");
  const body = evidence.querySelector(".body");
  for (const section of [body, evidence.querySelector(".overview"), $(".report ul")]) {
    check(section.scrollWidth <= section.clientWidth && section.scrollHeight <= section.clientHeight + 1, "Atum summary overflows");
  }
  for (const pick of picks) {
    const summary = pick.querySelector("summary");
    check(summary.querySelector(".caption")?.innerText && summary.scrollWidth <= summary.clientWidth + 1, "Clipped contribution");
    summary.click();
    check(pick.open && pick.querySelector('[data-kind="skill"] small')?.innerText, "Missing source");
    const sources = pick.querySelector(".sources");
    check(sources.clientWidth > summary.clientWidth && sources.scrollWidth <= sources.clientWidth + 1, "Skill evidence must span the pair");
  }
  evidence.querySelector(".equipment summary").click();
  body.scrollTop = body.scrollHeight;
  check(body.scrollTop > 0 && body.scrollWidth <= body.clientWidth, "Expanded evidence unreachable");
  check(evidence.querySelector(".equipment").getBoundingClientRect().bottom <= body.getBoundingClientRect().bottom + 1, "Clipped equipment");
  await tab("Proven teams");
  (await until(".tabpane.on .list .opt")).click();
  await delay(150);
  await tab("Reasoning");
  check(!$(".evidence") && $(".tabpane.on .slip"), "Generated reasoning leaked into reference");
  await press(".t-head button", "Details");
  check(!$(".stats").innerText.includes("Equipment ATK") && !$(".stats").innerText.includes("Generated"), "Generated setup leaked");
  await press(".t-head button", "Back to build");
  await tab("Reasoning");
  check($(".tabpane.on .evidence")?.innerText === content && !$(".stats"), "Stale reference after return");

  await choose("tiamat-impossible");
  check(!$(".ready select"), "Strategy offered for unsupported encounter");
  await build();
  check($(".decline.on")?.innerText.includes("No supported recommendation"), "Expected a decline");
  check(!$(".statsbtn, .stats, .evidence, .report, .lineup"), "Stale build after decline");
  return { viewport: [innerWidth, innerHeight], equipmentATK: atk, rows: rows.length, evidence: count };
}

try {
  await command("Runtime.enable");
  if (process.env.SIERO_TEST_WIDTH) {
    const width = Number(process.env.SIERO_TEST_WIDTH);
    await command("Emulation.setDeviceMetricsOverride", { width, height: width * 9 / 16, deviceScaleFactor: 1, mobile: false });
  }
  const { result, exceptionDetails } = await command("Runtime.evaluate", {
    expression: "(" + walkthrough.toString() + ")()", awaitPromise: true, returnByValue: true,
  });
  assert(!exceptionDetails, exceptionDetails?.exception?.description ?? exceptionDetails?.text);
  assert.deepEqual(errors, []);
  console.log("PASS Atum Auto Details, Reasoning / Proven round trip, unsupported raid", result.value);
} finally {
  if (process.env.SIERO_TEST_WIDTH) await command("Emulation.clearDeviceMetricsOverride");
  socket.close();
}
