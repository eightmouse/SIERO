// How many copies an import adds and which values they get. Run: node --test scripts/import-plan.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { places } from "../src/lib/import-overlap.ts";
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
  assert.equal(open.pictures, 2);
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

test("more in one picture than registered adds only the difference", () => {
  const sightings = [seen("a", { uncap: 4, level: 100 }), seen("a", { uncap: 4, level: 150 })];
  assert.equal(plan(sightings, [copy("1")]).total, 2);
  const { entry } = plan(sightings, [copy("1")]).done;
  assert.deepEqual([entry.expected_copies, entry.add, entry.update], [1, [{ uncap: 4 }], []]);
});

test("the new copies on a list get their own values when the registered ones are on it", () => {
  const sightings = [seen("a", { uncap: 4, level: 100 }), seen("a", { uncap: 4, level: 150 })];
  // Which of the two is registered isn't known, so the new one gets only what both share.
  const open = plan(sightings, [copy("1")]);
  assert.deepEqual([open.total, open.done.entry.expected_copies, open.done.entry.add, open.done.entry.update], [2, 1, [{ uncap: 4 }], []]);
  // The registered one is on the picture as it is, so the other one is new.
  assert.deepEqual(plan(sightings, [copy("1", { uncap: 4, level: 150 })]).done.entry.add, [{ uncap: 4, level: 100 }]);
  assert.deepEqual(plan([...sightings, seen("a", { uncap: 3 })], [copy("1", { uncap: 3, level: 1 }), copy("2", { uncap: 4, level: 100 })]).done.entry.add, [{ uncap: 4, level: 150 }]);
  // The player owns more than the picture shows: the copy left over keeps nothing it may not have.
  assert.deepEqual(plan(sightings, [copy("1", { uncap: 4, level: 150 })], 3).done.entry.add, [{}, {}]);
});

test("a registered copy that isn't on the picture has to be answered", () => {
  const sightings = [seen("a", { uncap: 4, level: 100 }), seen("a", { uncap: 4, level: 150 })];
  assert.equal(plan(sightings, [copy("1", { uncap: 4, level: 120 })]).total, null);
  // Both registered copies can only be the same one of the three.
  const three = [seen("a", { level: 1 }), seen("a", { level: 2 }), seen("a", { level: 3 })];
  assert.equal(plan(three, [copy("1", { level: 1 }), copy("2", { level: 1 })]).total, null);
  // Nobody confirmed that value, so it contradicts nothing. A stage agrees with a transcendence under way.
  assert.equal(plan(sightings, [copy("1", { level: 120 }, ["level"])]).total, 2);
  const under = { uncap: 5, transcendence: "started" };
  assert.deepEqual(plan([seen("a", under), seen("a", { uncap: 4 })], [copy("1", { uncap: 5, transcendence: 3 })]).done.entry.add, [{ uncap: 4 }]);
});

test("several pictures ask only when they could show an unregistered copy", () => {
  const sightings = [seen("a", { uncap: 4 }), seen("b", { uncap: 4 })];
  assert.equal(plan(sightings, [copy("1")]).total, null);
  const p = plan(sightings, [copy("1"), copy("2")]);
  assert.deepEqual([p.total, p.done.entry], [2, null]);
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

/** A screenshot of a list with 4 in a row. "." is an item that isn't SSR, "?" one nobody knows. A number after it is its level. */
const shot = (id, rows, size = 100) => ({ id, cells: rows.flatMap((r, y) => r.split(" ").flatMap((c, x) => (c === "." ? [] : [{
  x: 7 + x * size * 1.05, y: 9 + y * size * 1.07, width: size, item: c === "?" ? null : `weapon:${c[0]}`, changes: c.length > 1 ? { level: Number(c.slice(1)) } : {} }]))) });
/** The number of copies of an item, or null when it has to be asked. */
const count = (item, ...shots) => {
  const at = places(shots);
  const sightings = shots.flatMap((s) => s.cells.flatMap((c, n) => (c.item === `weapon:${item}`
    ? [{ picture: at.get(s.id)[n].list, spot: at.get(s.id)[n].spot, kind: "weapon", item_id: item, changes: c.changes }] : [])));
  return groups(sightings, [])[0].total;
};

test("a screenshot that continues another one shows the shared rows again", () => {
  const a = shot("a", ["a b c c", "c d e f"]), b = shot("b", ["c d e f", "f f g h"], 63);
  assert.deepEqual([count("c", a, b), count("f", a, b), count("f", b, a)], [3, 3, 3]);
  // The first and the last only meet through the one between them.
  const c = shot("c", ["f f g h", "h i k k"]);
  assert.deepEqual([count("f", a, c), count("f", a, b, c), count("h", c, a, b)], [null, 3, 2]);
});

test("values the other screenshot couldn't show are kept, and different ones are different copies", () => {
  const at = places([shot("a", ["a1 b c d"]), shot("b", ["a b2 c d"])]);
  assert.deepEqual(at.get("a"), at.get("b"));
  const [g] = groups([{ picture: "a", spot: "s", kind: "weapon", item_id: "w", changes: { uncap: 4 } }, { picture: "a", spot: "s", kind: "weapon", item_id: "w", changes: { level: 100 } }], []);
  assert.deepEqual([g.total, g.sightings[0].changes], [1, { level: 100, uncap: 4 }]);
  assert.equal(count("c", shot("a", ["a b c c"]), shot("b", ["a b c1 c", "d e f g"])), 2);
  assert.equal(count("b", shot("a", ["a b1 c d"]), shot("b", ["a b2 c d"])), null);
});

test("whatever isn't clear is asked", () => {
  // One item only: every shift would do.
  assert.equal(count("a", shot("a", ["b c d e", "a a a a"]), shot("b", ["a a a a", "f g h i"])), null);
  // Nothing in common but the item.
  assert.equal(count("a", shot("a", ["b c d a"]), shot("b", ["a e f g"])), null);
  // The same two rows twice: two shifts are possible.
  assert.equal(count("a", shot("a", ["a b c d", "a b c d"]), shot("b", ["a b c d", "a b c d"])), null);
  // An item that was missed in one of them, and one nobody knows.
  assert.equal(count("c", shot("a", ["a b c d", "e f g c"]), shot("b", ["e . g c", "h i k l"])), null);
  assert.equal(count("c", shot("a", ["a b c d", "e f g c"]), shot("b", ["e ? g c", "h i k l"])), 2);
  // Rows without SSR items count as rows, also when no two rows with them touch.
  assert.equal(count("c", shot("a", ["a b c d", ". . . .", "e f g c"]), shot("b", ["e f g c", ". . . .", ". . . .", "h i c l"])), 3);
  assert.equal(count("c", shot("a", ["a b c d", ". . . .", "e f g c"]), shot("b", ["a b c d", "e f g c"])), null);
  assert.equal(count("c", shot("a", ["a b c d", ". . . .", "e f g c"]), shot("b", ["e f g c", "h i k l"])), 2);
});
