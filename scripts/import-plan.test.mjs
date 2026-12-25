// How many copies an import adds and which values they get. Run: node --test scripts/import-plan.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { groups, outcome, validTotal } from "../src/lib/import-plan.ts";

const seen = (picture, changes = {}, item_id = "w", kind = "weapon") => ({ picture, kind, item_id, changes });
const none = { uncap: null, transcendence: null, level: null, skill_level: null, plus: null };
const copy = (uid, progression = {}, unverified = [], kind = "weapon") =>
  ({ kind, uid, item_id: "w", in_catalog: true, revision: "1", source: "manual", progression: { ...none, ...progression }, unverified });
const plan = (sightings, copies = [], total) => {
  const [group] = groups(sightings, copies, total === undefined ? {} : { [`${sightings[0].kind}:w`]: total });
  return { ...group, done: outcome(group) };
};

test("equal items in one picture are separate copies with their own values", () => {
  const { total, done } = plan([seen("a", { uncap: 4 }), seen("a", { uncap: 3 })]);
  assert.equal(total, 2);
  assert.deepEqual(done.entry, { kind: "weapon", item_id: "w", expected_copies: 0, add: [{ uncap: 4 }, { uncap: 3 }], update: [] });
});

test("equal items in different pictures have to be counted by the player", () => {
  const open = plan([seen("a"), seen("b")]);
  assert.deepEqual([open.total, open.least, open.done], [null, 1, null]);
  assert.deepEqual([open.pictures, open.most], [2, 1]);
});

test("two copies seen three times", () => {
  const sightings = [seen("a", { uncap: 4, level: 100 }), seen("a", { uncap: 4, level: 150 }), seen("b", { uncap: 4, level: 150 })];
  assert.equal(plan(sightings).least, 2);
  // Picture a shows both copies, so their values come from there.
  assert.deepEqual(plan(sightings, [], 2).done.entry.add, [{ uncap: 4, level: 100 }, { uncap: 4, level: 150 }]);
  assert.deepEqual(plan(sightings, [], 1).total, null, "one picture alone shows two");
});

test("more copies than sightings leaves the others not specified", () => {
  assert.deepEqual(plan([seen("a", { uncap: 4 })], [], 3).done.entry.add, [{ uncap: 4 }, {}, {}]);
});

test("a copy gets no values that may belong to another one", () => {
  // The one seen may be the registered copy.
  assert.deepEqual(plan([seen("a", { uncap: 4 })], [copy("1")], 2).done.entry.add, [{}]);
  // Three pictures of what may be one copy, and two owned.
  assert.deepEqual(plan([seen("a", { uncap: 4, level: 1 }), seen("b", { uncap: 4 }), seen("c", { uncap: 4 })], [], 2).done.entry.add, [{ uncap: 4 }, {}]);
  assert.deepEqual(plan([seen("a", { uncap: 4 }), seen("b", { uncap: 4 })], [], 3).done.entry.add, [{ uncap: 4 }, {}, {}]);
  // As many copies as sightings: each is its own.
  assert.deepEqual(plan([seen("a", { uncap: 4 }), seen("b", { uncap: 3 })], [], 2).done.entry.add, [{ uncap: 4 }, { uncap: 3 }]);
});

test("items already registered are not added again", () => {
  const p = plan([seen("a"), seen("a")], [copy("1"), copy("2")]);
  assert.equal(p.total, 2);
  assert.equal(p.done.entry, null);
});

test("more in one picture than registered has to be answered", () => {
  const sightings = [seen("a", { uncap: 4, level: 100 }), seen("a", { uncap: 4, level: 150 })];
  assert.equal(plan(sightings, [copy("1")]).total, null);
  const { entry } = plan(sightings, [copy("1")], 2).done;
  assert.deepEqual([entry.expected_copies, entry.add, entry.update], [1, [{ uncap: 4 }], []]);
});

test("a single registered copy is completed, and replaced values are named", () => {
  const { entry, replaces } = plan([seen("a", { uncap: 5, transcendence: "none", level: 200 })], [copy("7", { uncap: 4, level: 200 })]).done;
  assert.deepEqual(entry.add, []);
  assert.deepEqual(entry.update, [{ uid: "7", revision: "1", changes: { uncap: 5, transcendence: "none" } }]);
  assert.deepEqual(replaces, [{ field: "uncap", from: 4, to: 5 }]);
});

test("a stage is always sent with its stars, and an unverified value is confirmed", () => {
  const stage = plan([seen("a", { uncap: 5, transcendence: 5 })], [copy("7", { uncap: 5, transcendence: "started" })]).done;
  assert.deepEqual(stage.entry.update[0].changes, { transcendence: 5, uncap: 5 });
  const old = plan([seen("a", { uncap: 4 })], [copy("7", { uncap: 4 }, ["uncap"])]).done;
  assert.deepEqual([old.entry.update[0].changes, old.replaces], [{ uncap: 4 }, []]);
});

test("a transcendence of unknown stage never replaces a registered stage", () => {
  const seenStarted = seen("a", { uncap: 5, transcendence: "started", level: 230 });
  for (const stage of [1, 2, 3, 4]) {
    const { entry, replaces } = plan([seenStarted], [copy("7", { uncap: 5, transcendence: stage, level: 220 })]).done;
    assert.deepEqual([entry.update[0].changes, replaces], [{ level: 230 }, [{ field: "level", from: 220, to: 230 }]]);
    assert.equal(plan([seenStarted], [copy("7", { uncap: 5, transcendence: stage, level: 230 }, ["transcendence"])]).done.entry, null);
  }
  // Finished and still under way can't both be true, so the difference is shown.
  assert.deepEqual(plan([seenStarted], [copy("7", { uncap: 5, transcendence: 5, level: 230 })]).done.replaces, [{ field: "transcendence", from: 5, to: "started" }]);
  assert.deepEqual(plan([seenStarted], [copy("7", { uncap: 5, transcendence: "none", level: 230 })]).done.entry.update[0].changes, { transcendence: "started", uncap: 5 });
});

test("nothing new about a registered copy saves nothing", () => {
  assert.equal(plan([seen("a", { uncap: 4 })], [copy("7", { uncap: 4, level: 150 })]).done.entry, null);
});

test("sightings that disagree never settle a value", () => {
  const { entry } = plan([seen("a", { uncap: 5, transcendence: "started" }), seen("b", { transcendence: "started", level: 10 })], [], 1).done;
  assert.deepEqual(entry.add, [{}]);
});

test("a character is never counted", () => {
  const twice = plan([seen("a", { uncap: 4 }, "w", "character"), seen("b", { uncap: 4 }, "w", "character")]);
  assert.deepEqual([twice.total, twice.done.entry.add], [1, [{ uncap: 4 }]]);
  assert.equal(plan([seen("a", {}, "w", "character")], [copy("1", {}, [], "character")]).done.entry, null);
});

test("impossible numbers are not accepted", () => {
  for (const n of [0, 1.5, -1, 1000, NaN, null, undefined, "3"]) assert.equal(validTotal(n, 1), false, String(n));
  assert.equal(validTotal(1, 1), true);
});
