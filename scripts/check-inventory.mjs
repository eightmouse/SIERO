// Checks the Inventory in a private review build, through the app's own commands:
//   node scripts/check-inventory.mjs "standalone/review/SIERO Review.exe" [folder for pictures]
// It starts and stops that build itself. The review build has its own data folder, never the
// player's; what is in there is set aside first and put back at the end.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";

const exe = resolve(process.argv[2]);
assert(existsSync(join(dirname(exe), "review.json")), "Not a review build");
const data = join(process.env.APPDATA, "app.siero.desktop.review"), file = join(data, "user.sqlite");
const temp = mkdtempSync(join(tmpdir(), "siero-check-"));
const aside = join(temp, "aside");
const MINE = ["user.sqlite", "user.sqlite-wal", "user.sqlite-shm", "backups"];
const hash = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
const wait = (ms) => new Promise((done) => setTimeout(done, ms));

/** One running copy of the app, driven through its own page. */
async function start(port, web = port) {
  const app = spawn(exe, [], { stdio: "ignore", env: { ...process.env, SIERO_QUALIFICATION_DIR: undefined,
    WEBVIEW2_USER_DATA_FOLDER: join(temp, `web${web}`), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` } });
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
    if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.text);
    waiting.get(m.id)?.(m);
  });
  const send = (method, params = {}) => new Promise((done) => { waiting.set(++id, done); socket.send(JSON.stringify({ id, method, params })); });
  await send("Runtime.enable");
  const run = async (expression) => {
    const { result } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    assert(!result.exceptionDetails, result.exceptionDetails?.exception?.description ?? result.exceptionDetails?.text);
    return result.result.value;
  };
  for (let i = 0; i < 50 && !(await run("!!window.__TAURI_INTERNALS__ && !!document.querySelector('.nav button')")); i++) await wait(100);
  /** The answer, or { code } for a refusal. */
  const call = (name, args = {}) => run(`__TAURI_INTERNALS__.invoke(${JSON.stringify("inventory_" + name)}, ${JSON.stringify(args)}).catch(e => e)`);
  const exited = once(app, "exit");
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
  return { call, run, stop, errors, picture, status: () => run("__TAURI_INTERNALS__.invoke('status')") };
}

const clear = () => { for (const n of MINE) rmSync(join(data, n), { recursive: true, force: true }); };
const passed = (text) => console.log("ok  " + text);
const HIGH = 2n ** 53n + 1n;
const none = { uncap: null, transcendence: null, level: null, skill_level: null, plus: null };

/** A version 1 file: 1,500 weapons, 300 summons and 700 characters from the real catalog. */
function populate(schema) {
  const game = new DatabaseSync(join(dirname(exe), "game.sqlite"), { readOnly: true });
  const ids = (t, more = "") => game.prepare(`SELECT id, max_uncap AS top FROM ${t} WHERE rarity <> 'N' ${more} ORDER BY id`).all();
  const [weapons, summons, characters] = [ids("weapons", "AND weapon_type <> 'boost'"), ids("summons"), ids("characters")];
  game.close();
  registerable = weapons.length + summons.length + characters.length;
  const db = new DatabaseSync(file);
  db.exec(schema + "BEGIN;");
  const w = db.prepare("INSERT INTO owned_weapons (weapon_id, uncap, skill_level, plus) VALUES (?, ?, ?, ?)");
  const s = db.prepare("INSERT INTO owned_summons (summon_id, uncap) VALUES (?, ?)");
  const c = db.prepare("INSERT INTO owned_characters (character_id, uncap) VALUES (?, ?)");
  // Leaves a few of every rarity unregistered.
  const some = (list) => list.filter((_, i) => i % 10);
  // Every fifth weapon has a second copy.
  for (let i = 0; i < 1500; i++) { const x = weapons[((i % 1200) * 7) % weapons.length]; w.run(x.id, i % (x.top + 1), 1 + (i % 15), (i % 4) * 33); }
  for (let i = 0; i < 300; i++) { const x = some(summons)[i]; s.run(x.id, i % (x.top + 1)); }
  for (let i = 0; i < 700; i++) { const x = some(characters)[i]; c.run(x.id, i % (x.top + 1)); }
  // One copy above what JavaScript holds exactly, and a deleted one above that.
  db.exec(`INSERT INTO owned_weapons (uid, weapon_id) VALUES (${HIGH}, '${weapons[0].id}'), (${HIGH + 2n}, '${weapons[0].id}'); DELETE FROM owned_weapons WHERE uid = ${HIGH + 2n};`);
  db.exec("INSERT INTO saved_teams (name, team_json) VALUES ('光', '{}'); PRAGMA user_version = 1; COMMIT;");
  const rows = db.prepare("SELECT CAST(uid AS TEXT) AS uid, weapon_id AS id, uncap, skill_level, plus FROM owned_weapons ORDER BY owned_weapons.uid").all();
  db.close();
  return rows;
}

mkdirSync(data, { recursive: true });
mkdirSync(aside);
let app, other, saved = false, registerable;
try {
  for (const n of MINE) if (existsSync(join(data, n))) copyTree(join(data, n), join(aside, n));
  saved = true;
  clear();
  const schema = readFileSync(new URL("../crates/siero-core/schema/user_v1.sql", import.meta.url), "utf8");

  // 1. Upgrade of a populated file
  const old = populate(schema);
  app = await start(9611);
  let status = await app.status();
  assert.deepEqual([status.owned_weapons, status.owned_summons, status.owned_characters, status.storage.state], [1501, 300, 700, "ready"]);
  let list = await app.call("list");
  const weapons = list.copies.filter((c) => c.kind === "weapon");
  assert.deepEqual(weapons.map((c) => [c.uid, c.item_id, c.unverified, c.progression]), old.map((o) => [o.uid, o.id,
    [o.uncap && "uncap", o.uncap === 6 && "transcendence", o.skill_level > 1 && "skill_level", o.plus && "plus"].filter(Boolean), { uncap: o.uncap === 0 ? null : Math.min(5, o.uncap),
    transcendence: o.uncap === 6 ? "started" : null, level: null, skill_level: o.skill_level === 1 ? null : o.skill_level, plus: o.plus || null }]));
  assert(list.copies.every((c) => c.in_catalog && c.source === "v1"));
  assert.equal(readdirSync(join(data, "backups")).length, 1);
  assert.equal(weapons.at(-1).uid, String(HIGH));
  passed("a populated version 1 file is upgraded with every copy, and a backup");

  // 2. Every kind and rarity through the commands
  const catalog = await app.call("catalog");
  assert.equal(catalog.length, registerable);
  const count = (kind, id) => list.copies.filter((c) => c.kind === kind && c.item_id === id).length;
  const kept = [];
  for (const kind of ["character", "weapon", "summon"]) for (const rarity of ["R", "SR", "SSR"]) {
    const item = catalog.find((i) => i.kind === kind && i.rarity === rarity && !count(kind, i.id));
    const { row, previous } = await app.call("add", { kind, itemId: item.id, expectedCopies: 0 });
    assert.deepEqual([row.progression, previous], [none, null]);
    assert.equal((await app.call("add", { kind, itemId: item.id, expectedCopies: 0 })).code, "changed");
    const progression = { uncap: 1, transcendence: "none", level: 40, skill_level: kind === "weapon" ? "sp" : null, plus: 0 };
    const edited = await app.call("update", { kind, uid: row.uid, revision: row.revision, changes: progression });
    assert.deepEqual([edited.progression, edited.unverified], [progression, []]);
    const removed = await app.call("remove", { kind, uid: row.uid, revision: edited.revision });
    const back = await app.call("restore", { kind, uid: row.uid });
    assert.deepEqual([back.uid, back.progression], [row.uid, progression]);
    kept.push(back);
    assert(BigInt(removed.revision) < BigInt(back.revision));
    if (kind === "weapon") assert(BigInt(row.uid) > HIGH + 2n);
  }
  passed("add, edit, remove and undo work for R, SR and SSR of every kind; a double click adds one; large numbers stay exact");

  const doubtful = weapons.find((c) => c.unverified.join() === "uncap,skill_level,plus");
  const sure = await app.call("update", { kind: "weapon", uid: doubtful.uid, revision: doubtful.revision, changes: { uncap: doubtful.progression.uncap } });
  assert.deepEqual([sure.progression, sure.unverified], [doubtful.progression, ["skill_level", "plus"]]);
  passed("confirming one old value leaves the others unverified");

  // 3. Refusals
  const lone = kept[0], bad = (progression) => app.call("update", { kind: lone.kind, uid: lone.uid, revision: lone.revision, changes: progression });
  const code = async (answer) => { const a = await answer; return a.field ? `${a.code} ${a.field}` : a.code; };
  const add = (kind, itemId) => code(app.call("add", { kind, itemId, expectedCopies: 0 }));
  assert.deepEqual([await add("weapon", "1040008000"), await add("weapon", "1039900000"), await add("weapon", "x"), await add("thing", "x")],
    ["not_in_catalog", "not_registerable", "not_in_catalog", "invalid kind"]);
  assert.deepEqual([await code(bad({ uncap: 5 })), await code(bad({ uncap: "2" })), await code(bad({ transcendence: 2 })), await code(bad({ level: -4 })), await code(bad({ skill_level: 3 })), await code(bad({ pluss: 1 })), await code(app.call("remove", { kind: lone.kind, uid: Number(lone.uid), revision: lone.revision }))],
    ["invalid uncap", "invalid uncap", "invalid transcendence", "invalid level", "invalid skill_level", "invalid changes", "invalid uid"]);
  passed("picture numbers, upgrade materials and impossible values are refused with their code");

  // 4. A second window
  other = await start(9612);
  const seen = (await other.call("list")).copies.find((c) => c.kind === lone.kind && c.uid === lone.uid);
  const newer = await app.call("update", { kind: seen.kind, uid: seen.uid, revision: seen.revision, changes: none });
  const stale = await other.call("remove", { kind: seen.kind, uid: seen.uid, revision: seen.revision });
  assert.deepEqual([stale.code, stale.rows], ["changed", [newer]]);
  await other.stop();
  other = null;
  passed("a second window cannot overwrite a newer edit");

  // 5. A kill right after a save, then a normal close
  list = await app.call("list");
  const last = await app.call("add", { kind: "weapon", itemId: weapons[0].item_id, expectedCopies: count("weapon", weapons[0].item_id) });
  await app.stop(true);
  app = await start(9613);
  let again = await app.call("list");
  assert.deepEqual(again.copies.filter((c) => c.kind === "weapon" && c.uid === last.row.uid), [last.row]);
  assert.equal(again.copies.length, list.copies.length + 1);
  await app.stop();
  app = await start(9614);
  assert.deepEqual(await app.call("list"), again);
  passed("everything is there after a kill and after a restart");

  // 6. Sample teams never depend on the Inventory
  const profiles = await app.run("__TAURI_INTERNALS__.invoke('encounter_profiles')");
  const raid = Object.keys(profiles).sort()[0];
  const team = () => app.run(`__TAURI_INTERNALS__.invoke('build_team', { raid: ${JSON.stringify(raid)}, plan: 'auto' })`);
  const full = await team();

  // 7. Teams from the Inventory, on the screen
  /** Builds through the buttons, and reads what Team says. */
  const onScreen = (id) => app.run(`(async () => {
    const until = async (find) => { for (let i = 0; i < 100; i++) { const found = find(); if (found) return found; await new Promise((r) => setTimeout(r, 100)); } throw Error("Not on the screen: " + find); };
    const at = (css) => document.querySelector(css), nav = (name) => [...document.querySelectorAll(".nav button")].find((b) => b.innerText.trim() === name);
    nav("Raids").click();
    (await until(() => at('.bs[data-id="${id}"]'))).click();
    await new Promise((r) => setTimeout(r, 700));
    at(".dfoot .btn").click();
    await until(() => at(".screen.result.on") && (at(".verdict h2") && at(".encounter .mine") || at(".decline .panel h2") && !at(".decline .panel h2").innerText.startsWith("Building")));
    await new Promise((r) => setTimeout(r, 2500));
    return { team: at(".encounter .mine") ? at(".verdict h2").innerText : null, label: at(".encounter .inventory").innerText, refusal: at(".decline .panel h2")?.innerText ?? null, before: at(".before")?.innerText ?? null };
  })()`);
  const ask = (available = {}) => app.run(`__TAURI_INTERNALS__.invoke('inventory_team', { wish: ${JSON.stringify({ raid, plan: "auto", progression: "current", available })} })`);
  await app.run("localStorage.removeItem('siero.account')");
  // Most copies in the old file are too low to evaluate, so its team can't fill the grid.
  const few = await ask(), short = await onScreen(raid);
  const gaps = few.personal.open_places.find((o) => o.kind === "weapon");
  assert(few.team && gaps?.count > 0 && gaps.to_settle > 0 && gaps.not_supported > 0, JSON.stringify(few.refusal ?? few.personal.open_places));
  assert(short.team?.includes(few.team.class), JSON.stringify(short));
  assert.equal(await app.run('document.querySelectorAll(".wt.vacant").length'), gaps.count);
  await app.picture("too-few");
  passed("an Inventory with too few usable weapons gets a team with open places");
  // A new file with one copy of every SSR item. In the old one, copies come after a UID that the engine can't take.
  await app.stop();
  clear();
  app = await start(9618, 9614);
  // Three characters, a weapon and a summon are enough. Every other place stays open and says so.
  const small = [["character", "3040633000"], ["character", "3040481000"], ["character", "3040601000"], ["weapon", "1040612700"], ["summon", "2040306000"]], fire = "tiamat-aura-omega-impossible";
  const register = async (list) => {
    await app.run(`(async () => { for (const [kind, itemId] of ${JSON.stringify(list)}) await __TAURI_INTERNALS__.invoke("inventory_add", { kind, itemId, expectedCopies: 0 }); })()`);
    await app.run("setTimeout(() => location.reload(), 50), 0");
    await wait(3000);
  };
  await register(small.filter(([kind]) => kind !== "weapon"));
  const unarmed = await onScreen(fire);
  assert.deepEqual([unarmed.team, unarmed.refusal], [null, "Not enough weapons for this fight"]);
  passed("an Inventory without a usable weapon is refused with that reason");
  await register(small.filter(([kind]) => kind === "weapon"));
  const lean = await onScreen(fire), tiny = await app.run(`__TAURI_INTERNALS__.invoke('inventory_team', { wish: ${JSON.stringify({ raid: fire, plan: "auto", progression: "current", available: {} })} })`);
  const open = Object.fromEntries(tiny.personal.open_places.map((o) => [o.kind, o.count]));
  assert.deepEqual(open, { character: 2, weapon: 9, summon: 4 });
  assert.equal(tiny.personal.support.lending, "checked");
  assert(lean.team?.includes(tiny.team.class), JSON.stringify(lean));
  assert.deepEqual(await app.run(`[document.querySelectorAll(".pcard.vacant").length, document.querySelectorAll(".wt.vacant").length, document.querySelectorAll(".sm.vacant").length]`), [2, 9, 4]);
  await app.picture("open-places");
  passed("a very small Inventory gets a team, and every place it can't fill is shown as open");
  // Two copies of a weapon the game lets into a party once. The player states their skills under Account.
  const sword = "1040011900", copiesOf = async (id) => (await app.call("list")).copies.filter((c) => c.kind === "weapon" && c.item_id === id);
  const options = (await app.run("__TAURI_INTERNALS__.invoke('team_choices')")).weapon_skills[sword];
  const skills = Object.fromEntries([...options].reverse().map((o) => [o.slot, o.key]));
  for (const expectedCopies of [0, 1]) await app.call("add", { kind: "weapon", itemId: sword, expectedCopies });
  const swords = await copiesOf(sword), stated = { version: 1, weapon_skills: swords.map((c) => ({ uid: c.uid, item_id: sword, skills })) };
  await app.run(`localStorage.setItem("siero.account", ${JSON.stringify(JSON.stringify(stated))})`);
  await register([]);
  await onScreen(fire);
  const limited = await app.run(`(async () => { document.querySelector(".encounter .mine").click(); await new Promise((r) => setTimeout(r, 600));
    const title = [...document.querySelectorAll("dialog[open] h4")].find((h) => h.innerText.startsWith("Kept out by an equip limit"));
    title?.scrollIntoView(); return title && [title.querySelector("em").innerText, title.nextElementSibling.querySelector("summary span").innerText, title.nextElementSibling.querySelector("p").innerText]; })()`);
  assert.deepEqual(limited, ["1", "Only one Atma or Ultima weapon fits in a party, and Ultima Sword is already in it.", "Ultima Sword"]);
  await app.picture("equip-limit");
  passed("a second Ultima Sword is kept out of the team, and the rule is named");
  for (const c of await copiesOf(sword)) await app.call("remove", { kind: "weapon", uid: c.uid, revision: c.revision });
  await app.run("localStorage.removeItem('siero.account')");
  const more = catalog.filter((i) => i.rarity === "SSR" && !small.some(([kind, id]) => kind === i.kind && id === i.id)).map((i) => ({ kind: i.kind, itemId: i.id, expectedCopies: 0 }));
  await app.run(`(async () => { for (const a of ${JSON.stringify(more)}) await __TAURI_INTERNALS__.invoke("inventory_add", a); })()`);
  await app.run("setTimeout(() => location.reload(), 50), 0");
  await wait(3000);
  const answer = await ask();
  assert(answer.team, JSON.stringify(answer.refusal));
  assert.equal(answer.personal.copies.length, (await app.call("list")).copies.length);
  const shown = await onScreen(raid), { support, request } = answer.personal;
  assert(shown.team?.includes(answer.team.class) && shown.label.startsWith("Your Inventory"), JSON.stringify(shown));
  assert(answer.personal.package.class.unlock === "not_confirmed" && shown.before.replaceAll("\u00a0", " ").includes(`${support.name} ${support.uncap}★`) && shown.before.includes(answer.team.class), shown.before);
  await app.picture("team");
  // The player doesn't have the class: another team without it. Then they have everything the new one uses.
  const click = (css, name) => app.run(`(async () => { [...document.querySelectorAll(${JSON.stringify(css)})].find((b) => b.innerText.trim().startsWith(${JSON.stringify(name)})).click(); await new Promise((r) => setTimeout(r, 4000)); return { team: document.querySelector(".verdict h2")?.innerText, before: document.querySelector(".before")?.innerText, stale: !!document.querySelector(".stale") }; })()`);
  await click(".encounter .mine", "Your Inventory");
  const rebuilt = await click("dialog[open] .ask button", "I don't");
  const without = await ask({ classes: { unlocked: [], locked: [request.jobs[0].id] } });
  assert(without.team.class_id !== request.jobs[0].id && rebuilt.team.includes(without.team.class), JSON.stringify(rebuilt));
  const settled = await click(".before .yes", "I have");
  assert.deepEqual([settled.team, settled.stale, settled.before.includes("Unlocked?")], [rebuilt.team, false, false]);
  await app.picture("settled");
  const filtered = await app.run(`(async () => {
    const rest = () => new Promise((r) => setTimeout(r, 400)), button = (css, name) => [...document.querySelectorAll(css)].find((b) => b.innerText.trim().startsWith(name));
    const shown = () => +document.querySelector(".foot span").innerText.replace(/\\D/g, "");
    button(".nav button", "Inventory").click(); await rest();
    button(".kinds .chip", "Weapons").click(); await rest();
    const all = shown();
    document.querySelector(".filter").click(); await rest();
    button("#more-filters .grp button", "Omega").click(); await rest();
    const some = shown();
    document.querySelector("#more-filters .clear").click(); await rest();
    return [all, some, shown()];
  })()`);
  const omega = catalog.filter((i) => i.kind === "weapon" && ["omega", "omega rebirth"].includes(i.series)).length, every = catalog.filter((i) => i.kind === "weapon").length;
  assert.deepEqual(filtered, [every, omega, every]);
  passed("the Inventory filter shows exactly one weapon family, and clears again");
  assert.deepEqual(app.errors, []);
  passed(`without any setup, ${raid} gets a team from the Inventory, and "I don't" and "I have them all" are respected`);

  await app.stop();
  clear();
  // The same settings folder: what the player said has to outlive a restart.
  app = await start(9615, 9614);
  const said = await app.run("JSON.parse(localStorage['siero.account'])");
  assert.deepEqual([said.locked.classes, said.classes], [[request.jobs[0].id], [without.team.class_id]]);
  assert.deepEqual((await app.call("list")).copies, []);
  const empty = await team();
  for (const t of [full, empty]) delete t.evaluated;
  assert.deepEqual(empty, full);
  const nothing = await onScreen(raid);
  assert.deepEqual([nothing.team, nothing.refusal], [null, "Your Inventory is empty"]);
  await app.picture("empty");
  passed("an empty Inventory gives no team, and nothing is filled in from the sample");
  passed(`the sample team for ${raid} is the same with a full and an empty Inventory`);
  await app.stop();

  // 8. Files the app cannot use
  for (const [name, state, make] of [["damaged", "unavailable", () => writeFileSync(file, "not a database ".repeat(400))],
    ["newer", "newer_database", () => { const db = new DatabaseSync(file); db.exec("CREATE TABLE future (x); PRAGMA user_version = 9;"); db.close(); }]]) {
    clear();
    make();
    const before = hash(file);
    app = await start(name === "newer" ? 9616 : 9617);
    status = await app.status();
    assert.deepEqual([status.storage.state, status.owned_weapons, (await app.call("list")).copies], [state, null, null]);
    assert.equal((await app.call("add", { kind: "weapon", itemId: weapons[0].item_id, expectedCopies: 0 })).code, name === "newer" ? "newer_database" : "storage_unavailable");
    await app.stop();
    assert.equal(hash(file), before);
    passed(`a ${name} file is reported, the app opens and the file is unchanged`);
  }
  app = null;
} finally {
  await other?.stop(true);
  await app?.stop(true).catch(() => {});
  if (saved) {
    clear();
    for (const n of readdirSync(aside)) copyTree(join(aside, n), join(data, n));
  }
  await wait(500);
  try { rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch { console.log("left behind: " + temp); }
}

function copyTree(from, to) {
  if (!from.endsWith("backups")) return copyFileSync(from, to);
  mkdirSync(to, { recursive: true });
  for (const n of readdirSync(from)) copyFileSync(join(from, n), join(to, n));
}
