// Checks the account answers in a private review build, through its real screens and player file:
//   node scripts/check-account.mjs "standalone/review/SIERO Review.exe" [folder for pictures]
// It starts and stops that build itself, on data of its own. See review-app.mjs.
import assert from "node:assert/strict";
import { copyFileSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { clear, data, file, onEmptyData, passed, start, temp, wait } from "./review-app.mjs";

const KEY = "siero.account", sword = "1040011900";
const record = (more) => ({ version: 1, classes: [], skills: [], locked: { classes: [], skills: [] }, sub_aura_slots: null, weapon_skills: [], ...more });
let app, other, held;
/** A player file as that version made it, with one sword. */
const older = (version) => {
  const db = held = new DatabaseSync(file, { enableForeignKeyConstraints: false });
  db.exec("PRAGMA journal_mode = WAL");
  for (let v = 1; v <= version; v++) db.exec(readFileSync(new URL(`../crates/siero-core/schema/user_v${v}.sql`, import.meta.url), "utf8"));
  db.exec(`INSERT INTO owned_weapons (weapon_id, item_name, source) VALUES ('${sword}', 'Ultima Sword', 'manual'); PRAGMA user_version = ${version}`);
  return db;
};
/** Waits for the answers in the player file, up to ten seconds. A session's first one makes a backup before it is saved. */
const until = async (a, good) => {
  const from = Date.now();
  let r;
  do { r = (await a.answers()).record; if (good(r)) { await wait(200); return r; } await wait(100); } while (Date.now() - from < 10000);
  assert.fail(`Not saved: ${JSON.stringify(r)} ${JSON.stringify(await a.shown())}`);
};
/** The app with its Inventory loaded, and what it reads. */
const open = async (port, web) => {
  const a = await start(port, web);
  await wait(1500);
  a.answers = () => a.run("__TAURI_INTERNALS__.invoke('account_read')");
  a.local = (key = KEY) => a.run(`localStorage.getItem(${JSON.stringify(key)})`);
  a.keep = (text, key = KEY) => a.run(`localStorage.setItem(${JSON.stringify(key)}, ${JSON.stringify(text)})`);
  /** Goes to Inventory > Account, or stays there. */
  a.account = async () => { await a.run(`(async () => { const b = (css, t) => [...document.querySelectorAll(css)].find((x) => x.innerText.trim().startsWith(t)); b(".nav button", "Inventory").click(); await new Promise((r) => setTimeout(r, 700)); b(".kinds .chip", "Account").click(); for (let i = 0; i < 100 && !document.querySelector("button.cls"); i++) await new Promise((r) => setTimeout(r, 100)); await new Promise((r) => setTimeout(r, 300)); })()`); };
  a.slots = (text) => a.run(`[...document.querySelectorAll(".slots button")].find((b) => b.innerText.trim() === ${JSON.stringify(text)}).click()`);
  a.shown = () => a.run(`({ slots: document.querySelector(".slots .on")?.innerText.trim() ?? null, status: document.querySelector(".kept")?.innerText.trim() ?? null, notice: document.querySelector(".notice p")?.innerText ?? null, off: document.querySelectorAll(".slots button:disabled").length, classes: document.querySelectorAll("button.cls.on").length })`);
  return a;
};

await onEmptyData(async () => { try {
  // 1. Answers from before they were in the player file
  app = await open(9631);
  const [one, two] = (await app.run("__TAURI_INTERNALS__.invoke('team_choices')")).classes.map((c) => c.id);
  const old = record({ classes: [two, one], skills: ["both"], locked: { classes: [], skills: ["both"] }, sub_aura_slots: true, weapon_skills: [{ uid: "1", item_id: sword, skills: { 1: "a1" } }] });
  await app.keep(JSON.stringify(old));
  await app.stop();
  clear();
  app = await open(9632, 9631);
  let now = await app.answers();
  assert.deepEqual([now.origin, now.record], ["set", record({ classes: [one, two].sort(), sub_aura_slots: true })]);
  assert.deepEqual(JSON.parse(await app.local()), now.record);
  assert.deepEqual(JSON.parse(await app.local("siero.account.replaced")).weapon_skills, old.weapon_skills);
  await app.account();
  let seen = await app.shown();
  assert.deepEqual([seen.slots, seen.classes, seen.status], ["Open", 2, "Saved with your Inventory."]);
  assert.match(seen.notice, /^The skills you chose for Ultima Sword were left out/);
  await app.picture("account-left-out");
  await app.stop();
  app = await open(9633, 9631);
  await app.account();
  assert.equal((await app.shown()).notice, seen.notice);
  await app.run("document.querySelector('.notice button').click()");
  await wait(200);
  assert.deepEqual([(await app.shown()).notice, await app.local("siero.account.notice")], [null, null]);
  passed("old answers are taken over once, and what was left out is said until the player closes it");

  // 2. Two windows, each with its own local storage
  other = await open(9634);
  await other.account();
  await app.slots("Not open");
  await until(app, (r) => r.sub_aura_slots === false);
  await other.run(`document.querySelector("button.cls:not(.on)").click()`);
  await until(other, (r) => r.classes.length === 3);
  now = await app.answers();
  assert.deepEqual([now.record.sub_aura_slots, now.record.classes.length], [false, 3]);
  seen = await other.shown();
  assert.deepEqual([seen.slots, seen.classes], ["Not open", 3]);
  assert.deepEqual(JSON.parse(await other.local()), now.record);
  await other.stop();
  other = null;
  passed("two windows don't undo each other's answers");

  // 3. A weapon's skills through a removal and an undo
  const { row } = await app.call("add", { kind: "weapon", itemId: sword, expectedCopies: 0 });
  await app.run(`__TAURI_INTERNALS__.invoke("account_set_weapon_skill", { uid: "${row.uid}", slot: "1", skill: "a1" })`);
  await app.call("remove", { kind: "weapon", uid: row.uid, revision: row.revision });
  assert.deepEqual((await app.answers()).record.weapon_skills, [{ uid: row.uid, item_id: sword, skills: { 1: "a1" }, removed: true }]);
  await app.call("restore", { kind: "weapon", uid: row.uid });
  assert.deepEqual((await app.answers()).record.weapon_skills, [{ uid: row.uid, item_id: sword, skills: { 1: "a1" }, removed: false }]);
  passed("removing a weapon and undoing it keeps its skills");

  // 4. A save that fails
  const blocker = new DatabaseSync(file);
  blocker.exec("BEGIN IMMEDIATE");
  await app.account();
  const before = await app.shown();
  await app.slots("Open");
  await wait(100);
  assert.equal((await app.shown()).slots, "Open");
  await wait(7000);
  seen = await app.shown();
  assert.deepEqual([seen.slots, seen.classes], [before.slots, before.classes]);
  assert.match(seen.status, /^Not saved\. .+ Your saved answers are shown\.$/);
  await app.picture("account-not-saved");
  blocker.exec("ROLLBACK");
  blocker.close();
  await app.slots("Not sure");
  await until(app, (r) => r.sub_aura_slots === null);
  seen = await app.shown();
  assert.deepEqual([seen.slots, seen.status, (await app.answers()).record.sub_aura_slots], ["Not sure", "Saved with your Inventory.", null]);
  passed("an answer that can't be saved is taken back with the reason, and the next one works");

  // 5. A backup with answers is put back
  const backed = (await app.answers()).record;
  await app.stop();
  app = await open(9635, 9631);
  await app.account();
  await app.slots("Open");
  const later = await until(app, (r) => r.sub_aura_slots === true);
  await app.stop();
  // The backup SIERO made itself before this session's first change.
  const latest = readdirSync(join(data, "backups")).filter((n) => n.startsWith("user-edit-")).sort().at(-1);
  copyFileSync(join(data, "backups", latest), join(temp, "backup.sqlite"));
  clear();
  copyFileSync(join(temp, "backup.sqlite"), file);
  app = await open(9636, 9631);
  assert.deepEqual([(await app.answers()).record, JSON.parse(await app.local())], [backed, backed]);
  const { version, ...rest } = JSON.parse(await app.local("siero.account.replaced"));
  assert.deepEqual([rest.sub_aura_slots, rest.classes], [later.sub_aura_slots, later.classes]);
  passed("a backup brings its answers back, and the later ones are kept aside");

  // 6. Old answers that can't be read
  await app.keep("{ not a record");
  await app.stop();
  clear();
  app = await open(9637, 9631);
  assert.deepEqual([await app.answers(), await app.local("siero.account.damaged")], [{ origin: "set", record: record() }, "{ not a record"]);
  await app.account();
  assert.match((await app.shown()).notice, /^Your earlier account answers were damaged/);
  await app.picture("account-damaged");
  passed("damaged answers are kept aside, and the player is told");

  // 7. Answers from a newer SIERO
  const newer = JSON.stringify({ version: 99, classes: "a new shape" });
  await app.keep(newer);
  await app.stop();
  clear();
  app = await open(9638, 9631);
  await app.account();
  seen = await app.shown();
  assert.deepEqual([seen.off, seen.status], [3, "These answers were saved by a newer SIERO. Update SIERO to change them."]);
  assert.equal((await app.call("add", { kind: "weapon", itemId: sword, expectedCopies: 0 })).row.item_id, sword);
  assert.deepEqual([(await app.answers()).origin, await app.local()], ["empty", newer]);
  await app.picture("account-newer");
  passed("answers of a newer SIERO stay as they are, and the Inventory still works");
  await app.stop();

  // 8. A backup from before the answers were in the file
  clear();
  older(3).close();
  app = await open(9639);
  const mine = record({ classes: [one], sub_aura_slots: true, weapon_skills: [{ uid: "1", item_id: sword, skills: { 1: "a1" } }] });
  await app.keep(JSON.stringify(mine));
  await app.stop();
  clear();
  older(3).close();
  app = await open(9640, 9639);
  now = await app.answers();
  assert.deepEqual([now.origin, now.record.classes, now.record.sub_aura_slots, now.record.weapon_skills[0].skills], ["set", [one], true, { 1: "a1" }]);
  assert.equal((await app.call("list")).copies.length, 1);
  const kept = readdirSync(join(data, "backups")).filter((n) => n.startsWith("user-before-v4-"));
  assert.equal(kept.length, 1);
  await app.stop();
  passed("a backup without answers keeps the current ones, and the file from before the upgrade is kept");

  // 9. Taking over fails, and the Inventory still works
  clear();
  older(4);
  held.exec("BEGIN IMMEDIATE");
  app = await open(9641, 9639);
  await wait(7000);
  await app.account();
  seen = await app.shown();
  assert.equal(seen.off, 3);
  assert.match(seen.status, /^Your earlier answers couldn't be moved into your Inventory file/);
  assert.equal(JSON.parse(await app.local()).sub_aura_slots, true);
  held.exec("ROLLBACK");
  held.close();
  assert.equal((await app.call("add", { kind: "weapon", itemId: sword, expectedCopies: 1 })).row?.item_id, sword);
  await app.run("document.querySelector('.kept button').click()");
  assert.equal((await until(app, (r) => r.sub_aura_slots === true)).classes[0], one);
  assert.equal((await app.shown()).status, "Saved with your Inventory.");
  passed("answers that can't be taken over are kept, the Inventory works, and trying again takes them over");
  await app.stop();

  // 10. The file can't be upgraded
  clear();
  older(3).close();
  writeFileSync(join(data, "backups"), "");
  app = await open(9642, 9639);
  await app.account();
  seen = await app.shown();
  assert.equal(seen.off, 3);
  assert.match(seen.status, /couldn't be updated\. SIERO .*tries again at the next start\.$/);
  await app.picture("account-upgrade-failed");
  rmSync(join(data, "backups"));
  assert.equal((await app.call("add", { kind: "weapon", itemId: sword, expectedCopies: 1 })).row.item_id, sword);
  await app.stop();
  app = await open(9643, 9639);
  assert.equal((await app.answers()).record.sub_aura_slots, true);
  assert.equal((await app.call("list")).copies.length, 2);
  passed("a file that can't be upgraded still works, and the next start upgrades it and takes the answers over");
  assert.deepEqual(app.errors, []);
  await app.stop();
  app = null;
} finally {
  // An open file couldn't be put back.
  if (held?.isOpen) held.close();
  await other?.stop(true).catch(() => {});
  await app?.stop(true).catch(() => {});
} });
