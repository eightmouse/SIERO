// Checks importing screenshots in a private review build, with the real recognizer and player file:
//   node scripts/check-import.mjs "standalone/review/SIERO Review.exe" [folder for pictures] <screenshots...>
// It starts and stops that build itself, on data of its own. See review-app.mjs. It shows that the parts work
// together, not how well the recognizer reads: the screenshots stay private and only counts are printed.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { data, onEmptyData, passed, start, temp, wait } from "./review-app.mjs";

const shots = process.argv.slice(4).map((p) => resolve(p));
assert(shots.length, "Name at least one screenshot");
let app;
const press = (css, text = "", n = 0) => app.run(`(() => { const b = [...document.querySelectorAll(${JSON.stringify(css)})].filter((x) => !x.disabled && x.innerText.trim().startsWith(${JSON.stringify(text)}))[${n}]; b?.click(); return !!b; })()`);
const text = (css) => app.run(`document.querySelector(${JSON.stringify(css)})?.innerText.replace(/\\s+/g, " ").trim() ?? null`);
const helpers = () => Number(execFileSync("powershell", ["-NoProfile", "-Command", "@(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*recognizer*serve.py*' }).Count"], { encoding: "utf8" }).trim());
const give = async (files) => {
  const { result } = await app.send("Runtime.evaluate", { expression: "document.querySelector('.shelf input[type=file]')" });
  await app.send("DOM.setFileInputFiles", { objectId: result.result.objectId, files });
};
const until = async (seconds, what, good) => { for (const from = Date.now(); Date.now() - from < seconds * 1000; await wait(200)) if (await good()) return Date.now() - from; assert.fail(what); };
const reading = () => app.run(`[...document.querySelectorAll("section[aria-label] > header small")].some((x) => /Reading|Waiting/.test(x.innerText))`);
const sections = () => app.run(`[...document.querySelectorAll(".shelf section[aria-label]:not(.doubts)")].map((s) => ({ known: s.querySelectorAll(".mark[aria-checked=true]").length, asked: Number(/(\\d+) above/.exec(s.querySelector("header small").innerText)?.[1] ?? 0), note: s.querySelector(".remark")?.innerText ?? "" }))`);
/** What was kept of the player's corrections: the notes, each with its cut-out. */
const kept = () => {
  const folder = join(data, "recognition-feedback"), files = existsSync(folder) ? readdirSync(folder) : [];
  const notes = files.filter((f) => f.endsWith(".json"));
  assert.equal(files.length, notes.length * 2, files.join(", "));
  return notes.map((f) => { assert.equal(readFileSync(join(folder, f.replace(/json$/, "png"))).subarray(1, 4).toString(), "PNG"); return JSON.parse(readFileSync(join(folder, f), "utf8")); });
};
const toImport = async () => { await press(".nav button", "Inventory"); await until(15, "No import button", () => press(".kinds .chip", "Import")); await wait(300); };

await onEmptyData(async () => { try {
  const before = helpers();
  app = await start(9651);
  await toImport();
  assert.equal(helpers(), before);
  await give(shots);
  await wait(500);
  const ms = await until(15 + shots.length * 15, "Still reading", async () => !(await reading()));
  const seen = await sections(), known = seen.reduce((n, s) => n + s.known, 0);
  assert.equal(seen.length, shots.length);
  assert(known, "Nothing was recognized");
  const asked = seen.reduce((n, s) => n + s.asked, 0);
  assert.equal(await app.run("document.querySelectorAll('.doubts article').length"), asked);
  assert.equal(await app.run("document.querySelectorAll('.shelf canvas').length"), known + asked);
  assert.deepEqual((await app.call("list")).copies, []);
  await app.picture("import-read");
  console.log(`    ${shots.length} screenshots in ${(ms / 1000).toFixed(1)} s: ${seen.map((s) => `${s.known} of ${s.known + s.asked}`).join(", ")} recognized`);
  passed("the recognizer reads the screenshots, and nothing is registered yet");

  // One that was recognized is changed to another item, and one that wasn't is identified.
  const settled = () => app.run("!/Checking its values/.test(document.querySelector('.shelf').innerText)");
  let changed = 0, named = 0;
  for (let n = 0; n < known && !changed; n++) {
    // The open one is not a tile meanwhile, so it is closed again.
    assert(await press(".tile .look", "", n));
    await wait(100);
    assert(await press(".wide .acts button", "Other item"));
    await wait(150);
    changed = Number(await press(".wide .seek .offers button"));
    if (!changed) { await press(".wide .acts button", "Close"); await wait(100); }
  }
  if (await press(".doubts article .offers button")) named = 1;
  await wait(300);
  await until(10, "The values are still being checked", settled);
  assert.equal(kept().length, 0, "Kept before saving");

  // Where the screenshots can't tell the number, the smallest one they allow.
  for (let i = 0; await app.run("!!document.querySelector('.line.ask')"); i++) { assert(i < 500); await press(".line.ask .many button"); await wait(30); }
  await app.picture("import-selected");
  const label = await text("aside footer .btn");
  assert(await press("aside footer .btn", "Save"), label);
  await until(20, "Not saved", async () => /Saved to your Inventory/.test(await text(".shelf")));
  const { copies } = await app.call("list");
  assert.equal(copies.length, Number(/(\d+) new/.exec(label)[1]));
  assert(copies.every((c) => c.source === "import" && !c.unverified.length));
  assert(copies.some((c) => c.progression.level !== null));
  await until(5, "The helper is still running", () => helpers() === before);
  passed(`${copies.length} selected copies are saved together with one press, and the helper ends`);

  await until(5, "The corrections weren't kept", () => kept().length === changed + named);
  const notes = kept();
  assert.deepEqual([notes.filter((n) => n.was).length, notes.filter((n) => n.was === null).length], [changed, named]);
  assert(notes.every((n) => n.item.item_id !== n.was?.item_id && /^[0-9a-f]{64}$/.test(n.recognizer) && n.context.candidates));
  passed(`the ${notes.length} corrected items are kept as a cut-out and a note, and only after saving`);

  // Weapons with skills to choose stay out of every team until then, so the way there has to work.
  if (await press(".none .btn", "Choose skills")) {
    const open = () => app.run("document.querySelectorAll('.tile .lack').length");
    await until(5, "No weapon without its skills", async () => (await open()) > 0);
    const many = await open();
    await press(".tile");
    await until(5, "No skills to choose", () => app.run("!!document.querySelector('.skills select')"));
    await app.picture("import-skills");
    const slots = await app.run("document.querySelectorAll('.skills select').length");
    for (let i = 0; i < slots; i++) {
      assert(await app.run(`(() => { const s = document.querySelectorAll(".skills select")[${i}]; if (!s || s.disabled) return false; s.value = s.options[1].value; s.dispatchEvent(new Event("change", { bubbles: true })); return true; })()`), "A skill can't be chosen");
      await wait(400);
    }
    await until(5, "The weapon still needs its skills", async () => (await open()) === many - 1);
    passed(`the ${many} imported weapons that need their skills are named, and choosing them settles one`);
  }

  await app.stop();
  app = await start(9652, 9651);
  assert.deepEqual((await app.call("list")).copies, copies);
  passed("they are still there after a restart");

  await toImport();
  const bad = join(temp, "no-picture.png");
  writeFileSync(bad, "not a picture");
  await give([bad, shots[0]]);
  await wait(500);
  await until(40, "Still reading", async () => !(await reading()));
  const again = await sections();
  assert.match(again[0].note, /isn't a picture/);
  assert.deepEqual([again[1].known, again[1].asked], [seen[0].known, seen[0].asked]);
  // The one changed to another item is recognized as what it was, which isn't registered.
  assert(await app.run("[...document.querySelectorAll('.line small')].filter((x) => x.innerText.startsWith('New')).length") <= changed);
  passed("a file that isn't a picture is named, and a screenshot imported again registers nothing twice");

  // Closing in the middle of a picture
  await press(".shelf .bar .x"); await wait(200); await press(".shelf .bar .btn", "Discard"); await wait(300);
  await toImport();
  await give([shots.at(-1)]);
  await wait(900);
  await press(".shelf .bar .x");
  await until(5, "The helper is still running", () => helpers() === before);
  assert(await app.run("!!document.querySelector('.tools')"));
  assert.deepEqual((await app.call("list")).copies, copies);
  assert.equal(kept().length, notes.length);
  passed("closing while a screenshot is read ends the helper and changes nothing");
  assert.deepEqual(app.errors, []);
  await app.stop();
  app = null;
} finally { await app?.stop(true).catch(() => {}); } });
