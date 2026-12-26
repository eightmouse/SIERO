/**
 * The engine's sentences in the words players know from the game.
 *
 * Numbers, names and limits stay exactly as reported. A sentence that isn't listed is shown as the
 * engine wrote it, so nothing disappears; `check-presentation.mjs` reports it.
 */
type Rule = [RegExp, string | ((...found: string[]) => string)];

const cap = (s: string) => s.replace(/^./, (c) => c.toUpperCase());
const many = (n: string, one: string, more = `${one}s`) => `${n} ${n === "1" ? one : more}`;
/** "omega weapon skills" -> "Ω weapon skills" */
const group = (s: string) => ({ omega: "Ω", normal: "Normal", ex: "EX", odious: "Od", elemental: "Elemental" })[s.toLowerCase()] ?? cap(s);

/** A character's passive for weapon skills: "20% boost to Hellfire's and Ironflame's weapon skills". */
export const skillBoost = (n: string, families: string[]) =>
  `${n} boost to ${families.map(cap).join(", ").replace(/, ([^,]+)$/, " and $1")} weapon skills`;

const EFFECTS: Rule[] = [
  [/^party multiattack$/, "Multiattack up, all allies"],
  [/^party bonus damage$/, "Bonus DMG, all allies"],
  [/^personal bonus damage$/, "Bonus DMG, self"],
  [/^party bonus damage on triple attacks$/, "Bonus DMG on TA, all allies"],
  [/^buff removal$/, "Dispel"],
  [/^party CA boost$/, "C.A. DMG up, all allies"],
  [/^personal CA boost$/, "C.A. DMG up, self"],
  [/^triple attack$/, "Guaranteed TA, self"],
  [/^party protection$/, "Protection, all allies"],
  [/^party healing$/, "Healing, all allies"],
  [/^instant charge$/, "Instant charge, self"],
  [/^party charge (\+\d+%)$/, (_, n) => `Charge bar ${n}, all allies`],
  [/^(\d+) hits per normal attack$/, (_, n) => `Flurry (${n}-hit)`],
  [/^(\d+) skill hits$/, (_, n) => many(n, "skill hit")],
  [/^(\d+%) starting charge from reserve$/, (_, n) => `Charge bar +${n} at battle start, as a sub ally`],
  [/^(\d+%) boost to (.+) skills from reserve$/, (_, n, families) => skillBoost(n, families.split(", "))],
];
/** What a skill brings. Also names the values of one weapon copy, "double attack rate". */
export function effect(text: string): string {
  for (const [pattern, words] of EFFECTS) {
    const found = text.match(pattern);
    if (found) return typeof words === "string" ? words : words(...found);
  }
  return cap(text.replace(/\bdouble attack rate\b/g, "DA rate").replace(/\btriple attack rate\b/g, "TA rate").replace(/\bdamage cap\b/g, "DMG cap")
    .replace(/\b(atk|def|da|ta|hp)\b/g, (stat) => stat.toUpperCase()));
}

/** What an aura raises: "normal weapon skill boost" or "damage cap". */
export function aura(text: string): string {
  const skills = text.match(/^(normal|omega|ex|odious) weapon skill(?:s| boost)$/);
  if (skills) return `${group(skills[1])} weapon skills`;
  const atk = text.match(/^(\w+) ATK$/);
  if (atk) return `${group(atk[1])} ATK`;
  return text === "advantage" ? "Superior element DMG" : effect(text.replace(/^\w+ (HP|damage cap)$/, "$1"));
}

const TOOLS: Record<string, string> = {
  "buff removal": "Dispel", debuffs: "Debuffs", "charge attack support": "Charge attacks",
  "normal attack support": "Normal attacks", "multi-hit damage skills": "Multi-hit DMG skills",
};
/** What a team brings against a raid condition. */
export const tool = (text: string) => TOOLS[text] ?? effect(text);
const proof = (text: string) => text === "CA route enabled" ? "this strategy uses them"
  : text.replace(/^(\d+) removal skills$/, (_, n) => many(n, "skill")).replace(/^(\d+) distinct status families$/, (_, n) => many(n, "different debuff"))
    .replace(/^(\d+) triple attack sources$/, (_, n) => `${many(n, "ally", "allies")} with guaranteed TA`)
    .replace(/^(\d+) listed skill hits across the kit$/, (_, n) => `${many(n, "skill hit")}, all skills together`);

const signed = (n: string) => (n.startsWith("-") ? n.replace("-", "−") : `+${n}`);
const SENTENCES: Rule[] = [
  // The raid
  [/^Hit check (\d+)\. Listed multi-hit skills total (\d+) hits across the kit\.$/, (_, goal, n) => `This raid asks for ${many(goal, "hit")}. The team's DMG skills have ${n} in total, all skills together.`],
  [/^Debuff check (\d+)\. (\d+) distinct recognized debuff families available\.$/, (_, goal, n) => `This raid asks for ${many(goal, "debuff")}. The team brings ${many(n, "different debuff")} that SIERO recognizes.`],
  [/^Multi-target attacks make protection or recovery a requirement for this general-play profile\.$/, "The foe hits all allies, so SIERO only picks teams with protection or healing for the whole party."],
  [/^Encounter tools include (.+?) \((.+)\)\.$/, (_, what, how) => `${tool(what)} can help with a raid condition: ${proof(how)}.`],
  [/^(\d+) weapons carry (.+) skills\. The encounter adds (\d+)% family boost\.$/, (_, n, family, boost) => `This raid boosts ${cap(family)} weapon skills by ${boost}%. ${many(n, "weapon")} in the grid ${n === "1" ? "has" : "have"} them.`],
  [/^Skill damage is reduced by (\d+)% per level while active\. Prefer a non-skill damage route\.$/, (_, n) => `While its effect is active, the foe takes ${n}% less skill DMG per level. Normal attacks or charge attacks work better then.`],
  // Strategy and teamwork
  [/^Charge attacks disabled\. Charge tools receive no credit\.$/, "This strategy doesn't use charge attacks, so SIERO doesn't count charge bar effects."],
  [/^(\d+) of 3 active allies supply a strategy tool, encounter check, debuff or party safety\.$/, (_, n) => `${n} of 3 front-line allies ${n === "1" ? "helps" : "help"} with the strategy, the raid, debuffs or safety.`],
  [/^Party charge source (\+\d+%)\. Actors with personal charge tools: (\d+)\.$/, (_, n, own) => `Charge bar ${n} for all allies. Members who also fill their own: ${own}.`],
  [/^CA damage support from (.+)\.$/, (_, names) => `Raises C.A. DMG: ${names}.`],
  [/^Party multiattack buffs give party bonus damage more opportunities to apply\.$/, "Multiattack up for all allies means more hits, and each one can deal bonus DMG."],
  [/^Actors with triple attacks that can benefit from bonus damage: (\d+)\.$/, (_, n) => `Members with guaranteed TA who can use the bonus DMG: ${n}.`],
  [/^A personal bonus damage effect accompanies guaranteed triple attacks\.$/, "Someone has both guaranteed TA and bonus DMG of their own."],
  [/^(\d+) actors have a triple attack source\.$/, (_, n) => `${many(n, "member")} can get guaranteed TA.`],
  [/^The party multiattack buff supplements the individual triple attack sources\.$/, "Multiattack up for all allies adds to the members' own guaranteed TA."],
  [/^The hit and debuff tools give stronger evidence for a mixed plan than the available attack synergies\.$/, "Skill hits and debuffs suit this team better than focusing on normal or charge attacks."],
  [/^(.+) and (.+) complement each other through (.+)\. Overlap is unverified\.$/, (_, a, b, how) => `${a} and ${b} work well together: ${how === "charge support and CA tools" ? "charge bar and charge attack effects" : "bonus DMG and multiattack"}. SIERO hasn't checked whether their effects overlap.`],
  [/^Grid multiattack bonuses add (-?[\d.]+) DA and (-?[\d.]+) TA percentage points\.$/, (_, da, ta) => `The grid changes the DA rate by ${signed(da)}% and the TA rate by ${signed(ta)}%.`],
  // Equipment
  [/^(.+) can wield (.+)\. Grid at full HP includes (\S+) Omega ATK and (\S+) EX ATK\.$/, (_, job, weapon, omega, ex) => `${job} can equip ${weapon}. At full HP, the grid has ${omega} Ω ATK and ${ex} EX ATK.`],
  [/^(Main|Support) (.+) supplies (\+\d+%) (.+)\.$/, (_, slot, name, n, what) => `${name}'s ${slot === "Main" ? "main" : "support"} aura: ${aura(what)} ${n}.`],
  [/^(.+) provides the strongest recognized sub aura for (.+) \((.+)\)\.$/, (_, name, what, n) => `${name}'s sub aura: ${aura(what)} ${n}. It's the strongest of its kind here that SIERO recognizes.`],
  [/^No summon calls, unparsed clauses, special grid slots or position-dependent interactions evaluated\.$/, "Summon calls, effects SIERO can't read, special grid slots and effects that depend on party position aren't counted."],
  // Limits that belong to one raid condition
  [/^CA check (\d+) damage remains unverified\.$/, (_, n) => `This raid asks for ${(+n).toLocaleString("en-US")} C.A. DMG. SIERO can't calculate whether the team reaches it.`],
  [/^CA disabled\. The CA check is unavailable\.$/, "This raid asks for C.A. DMG, and this strategy doesn't use charge attacks."],
  [/^Unverified condition: (.+)\. No simultaneous use or threshold is assumed\.$/, (_, clause) => `Raid condition: ${clause}. SIERO doesn't check whether the team can do it in time.`],
  [/^Unsupported timing or damage condition: (.+)\.$/, (_, clause) => `Raid condition: ${clause}. SIERO can't check this yet.`],
  [/^Encounter effects outside this evaluation include (.+)\.$/, (_, what) => `This raid also has effects SIERO doesn't count: ${what}.`],
  [/^Listed skill hits alone fall short of the hit check\.$/, "Skill hits alone aren't enough for this raid's condition."],
  [/^Recognized debuff families fall short of this check\.$/, "The debuffs SIERO recognizes aren't enough for this raid's condition."],
];
/** Whether a sentence has words of its own here. */
export const worded = (sentence: string) => SENTENCES.some(([pattern]) => pattern.test(sentence));
export function say(sentence: string): string {
  for (const [pattern, words] of SENTENCES) {
    const found = sentence.match(pattern);
    if (found) return typeof words === "string" ? words : words(...found);
  }
  return sentence;
}

const CONDITIONS: Rule[] = [
  [/^Full HP, equipped auras and elemental advantage$/, "At full HP, with these auras and elemental superiority"],
  [/^Full HP · multiplies with ATK$/, "At full HP. Multiplies with ATK"],
  [/^Selected grid, auras and encounter$/, "With this grid, these auras and this raid"],
  [/^Passives of characters in the team$/, "Passives of characters in the team, for matching weapon skills"],
  [/^Matching family and reserve passive$/, "A sub ally's passive, for matching weapon skills"],
  [/^(.+ only) \((.+)\)\. Separate from grid-wide totals$/, (_, who, names) => `${who} (${names}). Not in the grid's totals`],
  [/^element:(\w+);advantage$/, (_, element) => `${cap(element)} allies only, with elemental superiority`],
  [/^element:(\w+)$/, (_, element) => `${cap(element)} allies only`],
  [/^Strongest matching sub aura(?: · (.+))?$/, (_, more) => `The strongest matching sub aura${more ? `. ${condition(more)}` : ""}`],
  [/^Chain burst cap only\. No damage forecast$/, "Chain burst DMG cap only"],
  [/^(\S+'s weapon skills)$/, (_, family) => cap(family)],
];
/** When a value in Details counts. */
export function condition(text: string): string {
  const plain = text.replace(/\.$/, "");
  for (const [pattern, words] of CONDITIONS) {
    const found = plain.match(pattern);
    if (found) return typeof words === "string" ? words : words(...found);
  }
  return text;
}
