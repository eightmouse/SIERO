// Run against the dedicated local SIERO WebView2 instance described in docs/composition-pilot.md.
import assert from "node:assert/strict";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import { contributor, isActive, kindOf } from "../src/lib/stats.ts";

const expected = process.argv[2] ? JSON.parse(readFileSync(process.argv[2], "utf8")) : null;
// What Details must show of each response: the interface's own label registry decides which rows
// belong there, the engine's response supplies every value.
for (const { Ok: team } of Object.values(expected ?? {})) {
  const number = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 });
  team.cells = team.details.filter(d => kindOf(d.label) && isActive(d.value, kindOf(d.label))).map(d => [d.label,
    d.value === null ? "—" : (kindOf(d.label).qualifier ?? "") + number.format(d.value) + (d.unit === "%" ? "%" : d.unit ? ` ${d.unit}` : "")]);
  team.boosts = team.details.map(contributor).filter(Boolean).map(c => c.from + number.format(c.value) + "%");
}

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
  const signal = AbortSignal.timeout(expected ? 240000 : 30000);
  for (;;) {
    const [event] = await once(socket, "message", { signal });
    const reply = JSON.parse(event.data);
    if (reply.id !== id) continue;
    assert(!reply.error, reply.error?.message);
    return reply.result;
  }
}

// Keep all UI assertions inside the actual rendered application.
async function walkthrough(matrix) {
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
  const build = async (element) => {
    const motion = !document.hidden && !matchMedia("(prefers-reduced-motion: reduce)").matches;
    const reveals = [];
    const observer = new MutationObserver(records => {
      for (const record of records) for (const node of record.addedNodes) {
        if (node.matches?.("canvas[data-element]")) reveals.push(node.dataset.element);
      }
    });
    observer.observe($(".stage").parentElement, { childList: true });
    try {
      const button = $(".dfoot .btn");
      button.click();
      button.click();
      await until(".screen.on .t-head");
      await delay(600);
      const expected = motion && element ? [element] : [];
      check(reveals.join() === expected.join(), "Unexpected build reveals: " + reveals.join());
      check(!$(".stage.revealing, canvas[data-element]"), "Build transition did not clear");
    } finally {
      observer.disconnect();
    }
  };

  await until('.bs[data-id="atum-impossible"]');
  if (matrix) {
    const keys = Object.keys(matrix);
    check(keys.length === 21, "Incomplete qualification matrix");
    for (const key of keys) {
      const team = matrix[key].Ok;
      const [raid, strategy] = key.split("/");
      await choose(raid);
      check($(".ready b")?.textContent === "P4 test inventory", "Expected P4 qualification mode");
      const select = await until(".ready select");
      select.value = strategy;
      select.dispatchEvent(new Event("change", { bubbles: true }));
      await delay(60);
      await build(team.element);
      check($(".inventory")?.textContent === "P4 test inventory", key + " inventory");
      check($(".verdict .ptitle")?.textContent.includes(team.class + " · " + team.strategy), key + " strategy");
      check($(".verdict p")?.textContent.includes(team.skills.join(" · ")), key + " class skills");
      const ids = [...document.querySelectorAll(".pcard[data-tip]")].map(b => b.dataset.tip.split(":")[1]);
      check(ids.join() === team.selections.characters.map(c => c.id).join(), key + " party " + ids);
      if (strategy !== "auto") continue;
      await press(".statsbtn", "i");
      const cells = [...document.querySelectorAll(".details .grid .cell")].filter(c => !(c.matches(".wide") && c.innerText.startsWith("Enmity")));
      check(cells.length === team.cells.length, key + " detail count " + cells.length + " for " + team.cells.length);
      for (const [label, value] of team.cells) {
        check(cells.some(c => c.title.split(" · Conditional: ")[0].replace(/ · not calculated yet$/, "") === label &&
          c.querySelector("b").textContent === value), key + " stat " + label);
      }
      const boosts = [...document.querySelectorAll(".details .eg li")].map(b => b.textContent.replace("◆", ""));
      check(boosts.sort().join() === team.boosts.sort().join(), key + " enhancements " + boosts);
      $(".statsbtn").click();
      await tab("Grid & summons");
      const slots = [...document.querySelectorAll(".tabpane.on .inspect")];
      check(slots.length === 18, key + " slots");
      for (const b of slots) {
        const [kind, id] = b.closest("[data-tip]").dataset.tip.split(":");
        const item = team.selections[kind === "weapon" ? "weapons" : "summons"][Number(b.dataset.slot)];
        check(item.id === id, key + " wrong equipment");
        b.click();
        await delay(25);
        const entry = $(".rack button[aria-pressed=true]");
        check(entry?.textContent.includes(item.name), key + " wrong list entry");
        if (item.copy_uid && team.evidence.some(e => e.kind === "equipment" && e.message.startsWith(item.name + " #" + item.copy_uid + " SL"))) {
          entry.click();
          await delay(40);
          check([...document.querySelectorAll(".epop .copy > b")].some(c => c.textContent.startsWith("#" + item.copy_uid + " ")), key + " copy UID");
        }
      }
      await tab("Reasoning");
      check($(".tabpane.on .evidence") && $(".checks") && $(".caveats"), key + " reasoning");
      const actors = [team.class_id, ...team.selections.characters.slice(0, 3).map(c => c.id)];
      for (const [i, actor] of actors.entries()) {
        const piece = $(".pieces .pc:nth-child(" + (i + 1) + ")");
        piece.click();
        await until(".pieces .pc:nth-child(" + (i + 1) + ").lit");
        check($(".evidence .pnh b").title === piece.title, key + " contribution selection");
        const skills = team.evidence.filter(e => e.kind === "skill" && e.actor_id === actor);
        if (!skills.length) {
          check(!$(".reasons button"), key + " unexpected skill");
          continue;
        }
        $(".reasons button").click();
        const dialog = await until("dialog[open]");
        const rows = [...dialog.querySelectorAll("[data-kind=skill] small")].map(s => s.textContent);
        check(rows.length === skills.length && skills.every(e =>
          rows.some(row => row.includes(e.skill + " · " + e.source) && row.includes(e.effects.join(", ")))),
          key + " skill evidence " + actor);
        dialog.querySelector("header button").click();
        await delay(50);
      }
      $(".caveats").click();
      await delay(100);
      const limits = [...document.querySelectorAll("dialog[open] .limits li")].map(li => li.textContent);
      check(limits.every(Boolean) && !limits.some(l => l.includes("{")) && limits.length === team.limits.length + 1, key + " caveats");
      $("dialog[open] header button").click();
      if (raid === "atum-impossible") {
        await tab("Proven teams");
        (await until(".tabpane.on .list .opt")).click();
        await delay(180);
        await tab("Reasoning");
        check(!$(".evidence") && $(".tabpane.on .slip"), "Generated evidence leaked");
        await press(".t-head button", "Back to build");
        check($(".inventory")?.textContent === "P4 test inventory" && $(".lineup"), "Return failed");
      }
    }
    await choose("tiamat-impossible");
    check(!$(".ready select"), "Unsupported plan");
    await build();
    check($(".decline.on") && !$(".statsbtn, .details, .evidence, .lineup"), "Stale result");
    return { qualified: keys.length };
  }
  await choose("atum-impossible");
  const plan = await until(".ready select");
  plan.value = "auto";
  plan.dispatchEvent(new Event("change", { bubbles: true }));
  await build("water");
  check($(".tabpane.on .lineup") && $(".inventory"), "Expected generated Party");
  await press(".statsbtn", "i");
  check($(".tabpane.on .lineup"), "Details changed tabs");
  const rows = [...document.querySelectorAll(".details .cell")];
  const value = label => rows.find(r => r.title.split(" · ")[0] === label)?.querySelector("b").textContent;
  check([...document.querySelectorAll(".details .hl b")].map(b => b.textContent).join("") === "———", "Missing totals");
  check(!value("Enmity (estimate)") && !value("Bonus damage (upper bound)"), "Inactive boost listed");
  check(value("Equipment ATK") && value("Max HP modifier") && $(".details .eg"), "Incomplete setup");
  check(rows.length && rows.every(r => r.querySelector("b").textContent), "Empty statistic");
  const atk = value("Equipment ATK");

  $(".statsbtn").click();
  $(".pcard").click();
  await delay(550);
  check($(".tabpane.on .evidence .pnh b")?.title === $(".pcard .cap b").innerText, "Party selection changed");
  await tab("Grid & summons");
  const slots = [...document.querySelectorAll(".tabpane.on .inspect")];
  const weapons = slots.filter(s => s.closest("[data-tip]").dataset.tip.startsWith("weapon:"));
  const ids = weapons.map(w => w.closest("[data-tip]").dataset.tip);
  check(slots.length === 18 && weapons.length === 10 && weapons[0].dataset.slot === "0" &&
    new Set(weapons.map(w => w.dataset.slot)).size === 10, "Lost weapon copy");
  check(document.querySelectorAll(".wlist button").length === new Set(ids).size && document.querySelectorAll(".slist button").length === 8, "Missing list entry");
  for (const [i, slot] of slots.entries()) {
    if (i > 1 && i < 10 && ids[i] !== ids[i - 1]) check(!ids.slice(1, i).includes(ids[i]), "Split weapon group");
    slot.click();
    await delay(40);
    const entry = $(".rack button[aria-pressed=true]");
    check(slot.ariaPressed === "true" && entry?.textContent.includes(slot.ariaLabel.split(" · ").slice(1).join(" · ")), "Mismatched equipment");
    entry.click();
    await delay(40);
    check($("#equip-pop")?.textContent.includes("Counted in this build"), "Missing contribution");
  }
  slots[0].click();

  await tab("Reasoning");
  const evidence = $(".tabpane.on .evidence");
  check(!$(".details") && evidence && $(".caveats") && !$(".panel.limits") && !$("dialog[open]") && $(".checks [data-kind=encounter]"), "Missing appraisal");
  $(".pieces .pc:nth-child(2)").click();
  await delay(60);
  const content = evidence.innerText;
  check(content.includes("What Yuel brings") && content.includes("Multiattack") && !content.includes("Starlit Sky"), "Expected effects first");
  check($(".substitutes").innerText.includes("Others you could use for Yuel") &&
    !$(".substitutes img") && !$(".plan").innerText.includes("%"), "Unevaluated claims");
  check($(".checks").innerText.includes("20 hits") && $(".checks").innerText.includes("Not checked") &&
    $(".foot").innerText.includes("Cassius"), "Missing warnings");
  const need = $(".checks button");
  need.focus();
  await delay(50);
  check(!$("#need-0").hidden && $("#need-0").innerText.includes("Hit check"), "Missing focus evidence");
  need.blur();
  const caveats = [...document.querySelectorAll(".limits li")].map(li => li.textContent);
  let count = [...document.querySelectorAll(".rn [role=tooltip]")].filter(t => !caveats.includes(t.textContent)).length;
  const pieces = [...document.querySelectorAll(".pieces .pc")];
  check(pieces.length === 6, "Expected class, front line, grid and summons");
  for (const [i, piece] of pieces.entries()) {
    piece.click();
    // Connector geometry is written on the next painted frame.
    await until('.pieces .pc:nth-child(' + (i + 1) + ').lit');
    await until('.thread path[d^="M"]');
    const kind = i < 4 ? "skill" : i === 4 ? "equipment" : "summon";
    check(piece.matches(".lit") && $(".ln.on") && $(".thread path").getAttribute("d"), "Lost connection");
    check(evidence.querySelector(".pnh b").title === piece.title, "Wrong contribution");
    const reasons = $(".reasons");
    const trigger = reasons.querySelector("button");
    check(trigger && !reasons.querySelector("details") && !$("dialog[open]"), "Expected compact contributions");
    check(reasons.scrollWidth <= reasons.clientWidth + 1 &&
      reasons.getBoundingClientRect().bottom <= evidence.getBoundingClientRect().bottom + 1, "Clipped summary");
    trigger.focus();
    trigger.click();
    await delay(80);
    const dialog = $("dialog[open]");
    const entries = dialog.querySelectorAll("[data-kind=" + kind + "]");
    check(entries.length && entries[0].open, "Missing " + kind);
    count += entries.length;
    for (const entry of entries) {
      if (!entry.open) entry.querySelector("summary").click();
      check(entry.open && entry.querySelector("small").innerText, "Missing source");
    }
    const paper = dialog.querySelector(".paper");
    paper.scrollTop = paper.scrollHeight;
    check(paper.scrollWidth <= paper.clientWidth + 1 &&
      paper.lastElementChild.getBoundingClientRect().bottom <= paper.getBoundingClientRect().bottom + 1, "Clipped evidence");
    dialog.querySelector("header button").click();
    await delay(60);
    check(!dialog.open && document.activeElement === trigger, "Focus lost after contribution");
  }
  for (const name of [".caveats", ".plan"]) {
    const trigger = $(name);
    trigger.focus();
    trigger.click();
    await delay(80);
    const dialog = $("dialog[open]");
    check(dialog?.contains(document.activeElement), "Missing modal focus");
    if (name === ".caveats") {
      check(dialog.querySelectorAll(".limits li").length === 7 && dialog.innerText.includes("Cassius"), "Missing caveats");
    } else {
      check(dialog.querySelector("[data-kind=strategy]") && dialog.innerText.includes("compositions evaluated"), "Missing strategy");
      count += dialog.querySelectorAll("[data-kind]").length;
    }
    dialog.querySelector("header button").click();
    await delay(60);
    check(!dialog.open && document.activeElement === trigger, "Focus lost after dismissal");
  }
  pieces[1].click();
  await tab("Proven teams");
  (await until(".tabpane.on .list .opt")).click();
  await delay(150);
  await tab("Reasoning");
  check(!$(".evidence") && $(".tabpane.on .slip"), "Generated reasoning leaked into reference");
  await press(".statsbtn", "i");
  check($(".details") && !$(".details").innerText.includes("Equip. ATK") && !$(".details .enh"), "Generated setup leaked");
  await press(".t-head button", "Back to build");
  await tab("Reasoning");
  check($(".tabpane.on .evidence")?.innerText === content && !$(".details"), "Stale reference after return");

  await choose("yggdrasil-arbos-omega-impossible");
  await build("wind");
  await tab("Reasoning");
  $(".pieces .pc:nth-child(4)").click();
  await delay(100);
  const bounds = selector => $(selector).getBoundingClientRect();
  check(bounds(".fit").bottom < bounds(".foot").top && bounds(".foot").bottom < bounds(".slip").bottom &&
    $(".foot").scrollHeight <= $(".foot").clientHeight, "Parchment warnings overlap");
  check(bounds(".reasons").bottom <= bounds(".evidence").bottom &&
    $(".reasons").scrollHeight <= $(".reasons").clientHeight, "Contribution overflow");
  const last = $(".reasons button:last-child");
  last.click();
  await delay(80);
  check($("dialog[open] details[open] small")?.innerText, "Missing dense contribution");
  $("dialog[open] header button").click();
  await delay(80);

  await choose("tiamat-impossible");
  check(!$(".ready select"), "Strategy offered for unsupported encounter");
  await build();
  check($(".decline.on")?.innerText.includes("No team this time"), "Expected a decline");
  check(!$(".statsbtn, .details, .evidence, .report, .lineup"), "Stale build after decline");
  return { viewport: [innerWidth, innerHeight], equipmentATK: atk, rows: rows.length, evidence: count };
}

try {
  await command("Runtime.enable");
  // The dedicated test WebView may be behind another desktop window.
  await command("Emulation.setFocusEmulationEnabled", { enabled: true });
  if (process.env.SIERO_TEST_WIDTH) {
    const width = Number(process.env.SIERO_TEST_WIDTH);
    await command("Emulation.setDeviceMetricsOverride", { width, height: width * 9 / 16, deviceScaleFactor: 1, mobile: false });
  }
  const { result, exceptionDetails } = await command("Runtime.evaluate", {
    expression: "(" + walkthrough.toString() + ")(" + JSON.stringify(expected) + ")", awaitPromise: true, returnByValue: true,
  });
  assert(!exceptionDetails, exceptionDetails?.exception?.description ?? exceptionDetails?.text);
  assert.deepEqual(errors, []);
  console.log(expected ? "PASS P4 desktop qualification" : "PASS Atum Auto Details, Reasoning / Proven round trip, Yggdrasil appraisal, unsupported raid", result.value);
} finally {
  await command("Emulation.setFocusEmulationEnabled", { enabled: false });
  if (process.env.SIERO_TEST_WIDTH) await command("Emulation.clearDeviceMetricsOverride");
  socket.close();
}
