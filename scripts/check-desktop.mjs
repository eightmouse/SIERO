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
  await press(".statsbtn", "i");
  check($(".tabpane.on .lineup"), "Details changed tabs");
  const rows = [...document.querySelectorAll(".stats .st")];
  const value = label => rows.find(r => r.querySelector(".lb").textContent === label)?.querySelector("b").textContent;
  check(value("Character HP") === "not calculated" && value("Character ATK") === "not calculated", "Missing totals");
  check(value("Enmity (estimate)") === "0%" && value("Bonus damage (upper bound)") === "0%", "Lost evaluated zero");
  check(value("Equipment ATK") && value("Max HP modifier") && $(".stats").textContent.includes("Summon auras"), "Incomplete setup");
  check($(".stats .condition")?.innerText.includes("Conditional · Full HP"), "Missing condition");
  check(rows.length === 24 && !$(".stats details[open]"), "Expected compact setup");
  for (const summary of document.querySelectorAll(".stats details summary")) {
    summary.click();
    check(summary.parentElement.open && summary.parentElement.querySelector(".st"), "Hidden evaluation");
  }
  const atk = value("Equipment ATK");

  $(".statsbtn").click();
  $(".pcard").click();
  await delay(550);
  check($(".tabpane.on .evidence .pnh b")?.innerText === $(".pcard .cap b").innerText, "Party selection changed");
  await tab("Grid & summons");
  const slots = document.querySelectorAll(".rack .strip button");
  check(slots.length === 18 && document.querySelectorAll(".inspect").length === 18, "Missing slots");
  for (const index of [10, 11]) {
    slots[index].click();
    await delay(50);
    check($(".rack strong").innerText === slots[index].getAttribute("aria-label"), "Wrong summon slot");
  }
  $(".inspect").click();
  await delay(50);
  check(slots[0].getAttribute("aria-pressed") === "true", "Main hand disconnected");

  await tab("Reasoning");
  const evidence = $(".tabpane.on .evidence");
  check(!$(".stats") && evidence && $(".limits li") && $(".checks [data-kind=encounter]"), "Missing appraisal");
  $(".pieces .pc:nth-child(2)").click();
  await delay(60);
  const content = evidence.innerText;
  let count = document.querySelectorAll(".checks [data-kind]").length;
  const pieces = [...document.querySelectorAll(".pieces .pc")];
  check(pieces.length === 6, "Expected class, front line, grid and summons");
  for (const [i, piece] of pieces.entries()) {
    piece.click();
    await delay(100);
    const kind = i < 4 ? "skill" : i === 4 ? "equipment" : "summon";
    check(piece.matches(".lit") && $(".ln.on") && $(".thread path").getAttribute("d"), "Lost connection");
    check(evidence.querySelector(".pnh b").innerText === piece.title, "Wrong contribution");
    const reasons = $(".reasons");
    const entries = reasons.querySelectorAll("[data-kind=" + kind + "]");
    check(entries.length && !reasons.querySelector("details[open]"), "Missing or expanded " + kind);
    count += entries.length;
    for (const summary of reasons.querySelectorAll("summary")) {
      summary.click();
      check(summary.parentElement.open && summary.parentElement.querySelector("small").innerText, "Missing source");
    }
    reasons.scrollTop = reasons.scrollHeight;
    check(reasons.scrollWidth <= reasons.clientWidth + 1 &&
      reasons.lastElementChild.getBoundingClientRect().bottom <= reasons.getBoundingClientRect().bottom + 1, "Clipped evidence");
  }
  for (const name of [".limits", ".plan"]) {
    $(name + " button").click();
    await delay(80);
    check($(name + ".expanded"), "Disclosure failed");
  }
  check($(".plan [data-kind=strategy]"), "Missing strategy");
  count += document.querySelectorAll(".plan [data-kind]").length;
  $(".plan button").click();
  pieces[1].click();
  await tab("Proven teams");
  (await until(".tabpane.on .list .opt")).click();
  await delay(150);
  await tab("Reasoning");
  check(!$(".evidence") && $(".tabpane.on .slip"), "Generated reasoning leaked into reference");
  await press(".statsbtn", "i");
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
