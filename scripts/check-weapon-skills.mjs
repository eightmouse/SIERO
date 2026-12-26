// Checks teams with weapon skills the player hasn't chosen, and the reasons for each piece, in a private review build with the real engine:
//   node scripts/check-weapon-skills.mjs "standalone/review/SIERO Review.exe" [folder for pictures] [raids...]
// It starts and stops that build itself, on data of its own. See review-app.mjs.
import assert from "node:assert/strict";
import { onEmptyData, passed, start, wait } from "./review-app.mjs";

const raids = process.argv.length > 4 ? process.argv.slice(4) : ["atum-impossible", "colossus-impossible"];
let app;
const press = (css, text = "") => app.run(`(() => { const b = [...document.querySelectorAll(${JSON.stringify(css)})].find((x) => !x.disabled && x.offsetParent && ((x.ariaLabel ?? "") + x.innerText).includes(${JSON.stringify(text)})); b?.click(); return !!b; })()`);
const texts = (css) => app.run(`[...document.querySelectorAll(${JSON.stringify(css)})].filter((x) => x.offsetParent).map((x) => x.innerText.replace(/\\s+/g, " ").trim())`);
const until = async (seconds, what, good) => { for (const from = Date.now(); Date.now() - from < seconds * 1000; await wait(150)) if (await good()) return; assert.fail(what); };
const mine = async () => (await app.run("__TAURI_INTERNALS__.invoke('account_read')")).record.weapon_skills;
const build = async (raid) => {
  assert(await press(".nav button", "Raids")); await wait(500);
  await until(10, `No raid ${raid}`, () => app.run(`(() => { const b = document.querySelector('.bs[data-id="${raid}"]'); b?.click(); return !!b; })()`));
  await wait(400); assert(await press(".dfoot .btn"), "No button to build");
  await until(60, `No team for ${raid}`, async () => (await texts(".verdict h2")).length > 0);
  await wait(1500);
};

await onEmptyData(async () => { try {
  app = await start(9661);
  // Every SSR character and summon, a few plain weapons, and every Dark Opus as an import registers it: without its skills.
  const opus = await app.run(`(async () => {
    const go = (c, a) => __TAURI_INTERNALS__.invoke(c, a), items = (await go("inventory_catalog")).filter((i) => i.rarity === "SSR"), { weapon_skills } = await go("team_choices");
    const dark = items.filter((i) => i.name.endsWith("of Renunciation")), plain = items.filter((i) => i.kind === "weapon" && !weapon_skills[i.id]).slice(0, 400).filter((_, n) => n % 40 === 0);
    for (const i of [...items.filter((i) => i.kind !== "weapon"), ...plain, ...dark]) {
      const { row } = await go("inventory_add", { kind: i.kind, itemId: i.id, expectedCopies: 0 });
      if (dark.includes(i)) await go("inventory_update", { kind: i.kind, uid: row.uid, revision: row.revision, changes: { uncap: 5, transcendence: "started", level: 220, skill_level: 20 } });
    }
    return dark.length;
  })()`);
  assert(opus > 0);
  await app.stop();
  app = await start(9662, 9661);

  await build(raids[0]);
  await press("button", "Grid"); await wait(700);
  assert((await texts(".tl")).some((t) => t.includes("Check skills") || t.includes("check skills")), "No weapon is marked");
  // Summons of other elements are common, so the team's element says nothing about them.
  const marks = await app.run(`Promise.all([...document.querySelectorAll(".tl[data-tip]")].map(async (t) => {
    const [kind, id] = t.dataset.tip.split(":"), info = await __TAURI_INTERNALS__.invoke("item_info", { kind, id });
    return [id, info?.element ?? "", (t.querySelector(".sel:not([hidden]) .em, .el .em")?.title ?? "").toLowerCase()]; }))`);
  assert(marks.length > 3 && marks.some(([, el]) => el));
  for (const [id, own, shown] of marks) assert.equal(shown, own === "any" ? "" : own, `The element of ${id}`);
  passed(`the ${marks.length} weapons and summons show their own element`);

  assert(await press(".wlist button", "Renunciation"), "No Dark Opus in the team"); await wait(400);
  const [about] = await texts(".epop");
  assert.match(about, /Skill 2 .+ · SIERO's pick/); assert.match(about, /Skill 3 .+ · SIERO's pick/);
  await app.picture("skills-weapon");
  passed("a Dark Opus without chosen skills is in the team, marked, with each skill named as SIERO's pick");

  assert.match(about, /WHY IT'S HERE Without it, \S.*OTHER WEAPONS OF YOURS .*(Compared with \d+ other weapon|You have no other weapon|None of your other weapons)/i);
  assert.match(about, /one piece at a time/);
  await app.run("document.querySelectorAll('.epop details').forEach((d) => (d.open = true))"); await wait(200);
  assert(await app.run("(() => { const r = document.querySelector('.epop').getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight; })()"), "The explanation leaves the window");
  await app.picture("reasons-weapon");
  passed("it says what happens without the weapon and what else could take its place");

  assert(await press(".epop .check")); await wait(400);
  const before = await texts("dialog[open] .set"), team = await texts(".tl .nm");
  assert(before.some((t) => t.includes("Renunciation")));
  await app.run("document.querySelector('dialog[open] .set').scrollIntoView({ block: 'center' })"); await app.picture("skills-check");
  assert.deepEqual(await mine(), [], "Skills were saved before the player confirmed them");
  await app.run("[...document.querySelectorAll('dialog[open] li')].find((x) => x.innerText.includes('Renunciation') && x.innerText.includes('It has these')).querySelector('button').click()");
  await until(5, "Not saved", async () => (await mine()).length === 1);
  await wait(300);
  assert.equal((await texts("dialog[open] .set")).length, before.length - 1);
  assert.deepEqual(await texts("dialog[open] .old"), [], "The team counts as out of date");
  assert.deepEqual(await texts(".tl .nm"), team);
  await app.run("document.querySelector('dialog[open]').close()");
  passed("confirming saves the skills, keeps the team and asks no more");

  await build(raids[0]);
  await press("button", "Grid"); await wait(700);
  // The search can take another path now, so this may be another team. In this Inventory the weapon stays.
  assert(await press(".wlist button", "Renunciation"), "The confirmed weapon isn't in the next team"); await wait(400);
  assert.match((await texts(".epop"))[0], /Skill 2 .+ · yours Skill 3 .+ · yours/);
  passed("the next build uses them as the player's own skills");

  // A sub summon either has a sub aura that counts, or says that only its ATK and HP do.
  let plain = 0;
  for (const place of ["S1", "S2", "S3", "S4"]) {
    if (!await press(".slist button", place)) continue;
    await wait(400);
    const [said] = await texts(".epop");
    assert.match(said, /COUNTED IN THIS BUILD .*(sub aura: |SIERO counts only its ATK and HP here)/i);
    assert.match(said, /The ATK estimate doesn't count damage caps|no other summon/);
    if (/only its ATK and HP/.test(said)) plain++;
  }
  passed(`every sub summon says what counts, ${plain} of them only ATK and HP`);

  assert(await press(".slist button", "Main,")); await wait(400);
  assert.match((await texts(".epop"))[0], /Every team needs a main summon/);
  await app.picture("reasons-summon");
  assert(await press(".slist button", "Friend support")); await wait(400);
  assert.doesNotMatch((await texts(".epop"))[0], /Why it's here/i);
  passed("the main summon is only compared with others, and nothing is claimed about the friend's");

  assert(await press("button", "Reasoning")); await wait(900);
  let listed = 0;
  for (const place of [1, 2, 3]) {
    await app.run(`document.querySelectorAll(".slip .ln")[${place}].click()`); await wait(300);
    const [panel] = await texts(".substitutes");
    assert.doesNotMatch(panel, /not evaluated/, "A front character isn't compared");
    if (!await press(".substitutes button.at")) continue;
    listed++; await wait(300);
    const said = await app.run("document.querySelector('dialog[open]').innerText.replace(/\\s+/g, ' ')");
    assert.match(said, /Compared with \d+ other character.*doesn't compare the characters' own damage/);
    if (listed === 1) await app.picture("others-character");
    await app.run("document.querySelector('dialog[open]').close()");
  }
  assert(listed, "No front character has an alternative");
  passed(`${listed} front characters list others the player owns, with what changes`);

  // Whoever adds to the boosts under Details says so in Reasoning, in front as well as a sub ally.
  let boosted = 0;
  const passives = async () => {
    assert(await press(".statsbtn")); await wait(400);
    const listed = (await texts(".details .eg li")).filter((t) => t.includes("Characters"));
    assert(await app.run("document.querySelector('.details').getBoundingClientRect().bottom <= innerHeight"), "Details leaves the window");
    if (listed.length) await app.picture("details-characters");
    // A source the window leaves out would make its list fall short of the engine's total.
    const groups = await app.run("[...document.querySelectorAll('.details .eg')].map((g) => [...g.querySelectorAll('.cell b, li b')].map((b) => parseFloat(b.textContent.replace(/[^\\d.]/g, ''))))");
    assert(groups.length, "No weapon skill enhancements");
    for (const [total, ...from] of groups) assert(Math.abs(total - from.reduce((a, b) => a + b, 0)) < 0.2, `The sources ${from.join(" + ")} don't give the total ${total}`);
    assert(await press(".statsbtn")); await wait(200);
    if (!listed.length) return;
    assert(await press("button", "Reasoning")); await wait(700);
    let counted = 0;
    for (const place of [1, 2, 3, 4, 5]) {
      await app.run(`document.querySelectorAll(".slip .ln")[${place}].click()`); await wait(300);
      if (!await press(".evidence button")) continue;
      await wait(200);
      const effects = await app.run("[...document.querySelectorAll('dialog[open] details')].map((d) => d.textContent.replace(/\\s+/g, ' ')).filter((t) => t.includes('weapon skills'))");
      await app.run("document.querySelector('dialog[open]').close()");
      for (const text of effects) {
        assert.match(text, /\d+% boost to [A-Z].+ weapon skills/);
        if (!text.includes("Not counted")) counted++; else assert.match(text, /isn't confirmed that they add up/);
      }
    }
    assert(counted, "Details lists a boost from characters, but no character has it"); boosted++;
  };
  await passives();

  let capped = 0;
  const caps = async () => {
    assert(await press(".statsbtn")); await wait(400);
    const row = (await texts(".details .cell")).find((t) => t.startsWith("DMG cap")), [all] = await texts(".details");
    if (row) { capped++; assert.match(row, /incomplete/); assert.match(all, /DMG cap is incomplete\. SIERO adds up/); await app.picture("details-cap"); }
    assert(await press(".statsbtn")); await wait(200);
  };
  await caps();

  for (const raid of raids.slice(1)) { await build(raid); await app.picture(`skills-${raid}`); passed(`${raid} gets a team`); await caps(); await passives(); }
  assert(capped, "No team here has a total for the damage cap");
  assert(boosted, "No team here has a character that boosts weapon skills");
  passed(`boosts from characters are listed and explained in ${boosted} teams`);
  passed(`the total of the damage cap is marked incomplete in ${capped} teams`);

  // Every copy of an Odious weapon has a drawback of its own, which nobody stated.
  const known = await app.run(`(async () => {
    const go = (c, a) => __TAURI_INTERNALS__.invoke(c, a), odious = (await go("inventory_catalog")).filter((i) => i.kind === "weapon" && i.name.endsWith(" Verboten"));
    for (const i of odious) for (const expectedCopies of [0, 1]) await go("inventory_add", { kind: i.kind, itemId: i.id, expectedCopies });
    return odious.length;
  })()`);
  assert(known > 0, "No Odious weapon in the catalog");
  await app.stop();
  app = await start(9663, 9661);
  await build(raids[0]);
  assert((await texts(".num")).some((t) => t.includes("a drawback isn't counted")), "Party doesn't mention the drawback");
  await press("button", "Grid"); await wait(700);
  const marked = (await texts(".wlist button")).filter((t) => t.includes("Verboten"));
  assert(marked.length, "No Odious weapon in the team");
  for (const t of await texts(".wlist button")) assert.equal(/!/.test(t), t.includes("Verboten"), `The mark of ${t}`);
  assert(await press(".wlist button", "Verboten")); await wait(400);
  const [odd] = await texts(".epop");
  assert.match(odd, /Its drawback differs from copy to copy/); assert.match(odd, /not settled/); assert.doesNotMatch(odd, /Weaker(?!, not settled)/);
  await app.picture("drawback-weapon");
  await app.run("document.body.click()"); await wait(200);
  assert(await press(".statsbtn")); await wait(400);
  const said = (await texts(".details .partly")).filter((t) => t.includes("differs from copy to copy"));
  assert.equal(said.length, 1, "Details says it once");
  for (const name of new Set(marked.map((t) => t.match(/[A-Z][A-Za-z' -]+ Verboten/)[0]))) assert.equal(said[0].split(name).length, 2, `${name} is named once`);
  assert(await app.run("document.querySelector('.details').getBoundingClientRect().bottom <= innerHeight"), "Details leaves the window");
  await app.picture("drawback-details");
  assert(await press(".statsbtn")); await wait(200);
  passed(`${marked.length} Odious weapons in the team are marked, their drawback is named once, and no comparison looks settled`);

  assert(await press(".nav button", "Raids")); await wait(500);
  await app.run(`document.querySelector('.bs[data-id="belmervolk-impossible"]').click()`); await wait(500);
  assert(await press(".nav button", "Team")); await wait(700);
  assert(await press("button", "Proven teams"), "No Proven teams");
  await until(20, "No recorded team", async () => (await texts(".list .opt")).length > 0);
  let recorded = 0;
  for (let i = 0; i < (await texts(".list .opt")).length; i++) {
    await app.run(`document.querySelectorAll(".list .opt")[${i}].click()`); await wait(400);
    const names = await app.run("[...document.querySelectorAll('.board .wt:not(.Open)')].map((b) => b.title)"), notes = await texts(".board .left");
    const own = names.filter((n) => n.endsWith("Verboten")), note = notes.find((t) => t.includes("differs from copy to copy"));
    assert.equal(!!note, own.length > 0, `Recorded team ${i + 1}`);
    if (note && !recorded++) await app.picture("drawback-proven");
    for (const name of own) assert(note.includes(name), name);
  }
  assert(recorded, "No recorded team here has an Odious weapon");
  passed(`${recorded} recorded teams name their Odious weapons the same way`);
  assert.deepEqual(app.errors, []);
  await app.stop();
  app = null;
} finally { await app?.stop(true).catch(() => {}); } });
