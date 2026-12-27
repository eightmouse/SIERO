// Run with a P17 private desktop build. The review harness supplies disposable Inventory.
import assert from "node:assert/strict";
import { onEmptyData, passed, start } from "./review-app.mjs";

const target = ({ uid, revision }) => ({ uid, revision });
const progressExceptLevel = ({ progression: { skill_level, ...rest } }) => rest;

await onEmptyData(async () => {
  const app = await start(9637);
  const catalog = await app.call("catalog");
  const item = catalog.find((row) => row.kind === "weapon" && row.series === "dark opus" && row.max_uncap === 6);
  assert(item, "Expected a transcending Dark Opus weapon in the approved catalog");
  const kind = "weapon";
  const add = async (expectedCopies) => {
    const { row } = await app.call("add", { kind, itemId: item.id, expectedCopies });
    assert(row);
    return row;
  };
  const update = (row, changes) => app.call("update", { kind, ...target(row), changes });
  const batch = (rows, skillLevel) => app.call("update_weapon_skill_levels", { itemId: item.id, targets: rows.map(target), skillLevel });
  const list = () => app.call("list");
  const first = await update(await add(0), { uncap: 5, transcendence: 2, skill_level: 15 });
  const second = await update(await add(1), { uncap: 5, transcendence: 5 });
  const third = await update(await add(2), { uncap: 4 });
  for (const row of [first, second, third]) {
    assert.equal(typeof row.uid, "string");
    assert.equal(typeof row.revision, "string");
  }

  let before = await list();
  let edited = await batch([third, second], "sp");
  assert.deepEqual(edited.map((row) => [row.uid, row.progression.skill_level]), [[third.uid, "sp"], [second.uid, "sp"]]);
  assert.deepEqual(edited.map(progressExceptLevel), [third, second].map(progressExceptLevel));
  let after = await list();
  assert.equal(BigInt(after.revision), BigInt(before.revision) + 1n);
  assert.deepEqual(after.copies.find((row) => row.uid === first.uid), first);

  before = after;
  const stale = await batch([edited[0], second], 12);
  assert.equal(stale.code, "changed");
  assert.deepEqual(await list(), before);
  const invalid = await batch(edited, 51);
  assert.equal(invalid.code, "invalid");
  assert.deepEqual(await list(), before);
  edited = await batch(edited, 12);
  assert.deepEqual(edited.map((row) => row.progression.skill_level), [12, 12]);
  const cleared = await batch(edited, null);
  assert.deepEqual(cleared.map((row) => row.progression.skill_level), [null, null]);
  assert.deepEqual(cleared.map(progressExceptLevel), [third, second].map(progressExceptLevel));
  passed("camelCase IPC accepts string keys, SP, numeric and null, preserves input order and rejects stale or invalid edits atomically");

  await app.run(`(async () => {
    const get = (selector) => document.querySelector(selector);
    const press = (selector, name) => [...document.querySelectorAll(selector)].find((b) => b.innerText.trim().startsWith(name))?.click();
    const until = async (find) => {
      for (let i = 0; i < 75; i++) {
        const result = find();
        if (result) return result;
        await new Promise((resolve) => setTimeout(resolve, 80));
      }
      throw Error("Timed out: " + find);
    };
    const set = (node, value) => {
      node.value = value;
      node.dispatchEvent(new Event(node instanceof HTMLSelectElement ? "change" : "input", { bubbles: true }));
    };
    press(".nav button", "Inventory");
    await until(() => get(".kinds .chip"));
    press(".kinds .chip", "Weapons");
    set(await until(() => get('input[aria-label="Search by name"]')), ${JSON.stringify(item.name)});
    const tile = await until(() => get('.tile[data-tip=' + JSON.stringify("weapon:" + ${JSON.stringify(item.id)}) + ']'));
    tile.click();
    await until(() => get(".group-button"));
    get(".group-button").click();
    const checks = await until(() => {
      const rows = [...document.querySelectorAll('.batch input[type="checkbox"]')];
      return rows.length === 3 && rows;
    });
    if (JSON.stringify(checks.map((check) => check.checked)) !== "[false,true,true]") throw Error("Confirmed copy should be excluded: " + JSON.stringify(checks.map((check) => check.checked)));
    set(get('.batch select'), "number");
    set(await until(() => get('.batch input[type="number"]')), "13");
    (await until(() => get('.batch .actions button:not([type]):enabled'))).click();
    await until(() => get('.batch-notice')?.textContent.includes("Saved skill level for 2 copies"));
    const first = get('[data-uid="' + ${JSON.stringify(first.uid)} + '"] .line');
    if (first.getAttribute("aria-expanded") !== "true") first.click();

    const artwork = () => get('aside[aria-label="Selected item"] .top .pic');
    await until(() => get('.stage-caption')?.textContent.includes("Copy 1 · Transcendence stage 2") &&
      artwork()?.querySelector('.generic') && artwork()?.querySelector('img')?.naturalWidth);
    if (!get('.copy.open .skill-summary')?.textContent.includes("15")) throw Error("Excluded copy changed");
    get('.copy.open button[aria-label="Transcendence stage 3"]').click();
    await until(() => get('.stage-caption')?.textContent.includes("Copy 1 · Transcendence stage 3"));
    if (!artwork()?.querySelector('.generic')) throw Error("Generic artwork no longer disclosed after stage change");
    get('.copy.open .skill-summary button').click();
    set(await until(() => get('.copy.open .skill select')), "unknown");
    (await until(() => get('.copy.open .skill-form button:enabled'))).click();
    await until(() => !get('.copy.open .skill-form') && get('.copy.open .skill-summary')?.textContent.includes("Not specified"));
    return true;
  })()`);
  const last = (await list()).copies;
  assert.deepEqual(last.map((row) => [row.uid, row.progression.skill_level]), [[first.uid, null], [second.uid, 13], [third.uid, 13]]);
  assert.equal(last[0].progression.transcendence, 3);
  assert.deepEqual(last.slice(1).map(progressExceptLevel), [second, third].map(progressExceptLevel));
  assert.deepEqual(app.errors, []);
  passed("group UI protects the confirmed exception, saves selected copies, refreshes registered stage and clears one copy independently");
  await app.stop();
});
