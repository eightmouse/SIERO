//! The first slice of the team engine: picking a weapon grid.
//!
//! It follows the wiki's damage formula:
//!
//! ```text
//! raw = base ATK × Π (1 + bucket)        buckets: normal, omega, odious, EX, elemental
//! normal bucket = Σ normal weapon skills × (1 + normal summon boost) + normal ATK auras
//! omega bucket  = Σ omega weapon skills  × (1 + omega summon boost)
//! elemental     = element advantage (+50%) + elemental ATK auras
//! ```
//!
//! then multiplies by the expected number of hits per turn (double and triple
//! attacks) and applies the normal-attack soft cap. Effects the pack doesn't
//! describe yet are simply not counted, and are reported as such.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::error::Result;
use crate::model::Element;

/// One resolved number from a weapon skill or aura.
#[derive(Debug, Clone, Serialize)]
pub struct Bonus {
    pub stat: String,
    pub group: String,
    /// Percent, or the formula coefficient for HP-based skills.
    pub value: f64,
    pub formula: Option<String>,
    /// Extra requirement, e.g. "weapon_type:staff" (counts weapons of a type), or a limit
    /// from the skill's text such as "main_weapon" (see `skill_text`).
    #[serde(default)]
    pub condition: Option<String>,
    /// Upper limit for stacking effects (Voltage), in the same unit as `value`.
    #[serde(default)]
    pub cap: Option<f64>,
}

/// One choice for a selectable skill slot (an Ultima gauph key, an Opus pendulum or chain...).
#[derive(Debug, Clone, Serialize)]
pub struct KeyOption {
    pub key: String,
    pub name: String,
    pub bonuses: Vec<Bonus>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GridWeapon {
    pub id: String,
    pub name: String,
    pub weapon_type: String,
    pub atk: f64,
    pub skill_level: u32,
    pub bonuses: Vec<Bonus>,
    /// Skills on this weapon the engine can't read yet.
    pub unread_skills: u32,
    pub series: Option<String>,
    /// Bonuses that don't depend on any choice.
    pub fixed: Vec<Bonus>,
    /// Selectable skill slots: (skill slot, options).
    pub key_slots: Vec<(u32, Vec<KeyOption>)>,
    /// Chosen option index per key slot.
    pub chosen: Vec<usize>,
    /// Unread skills outside the key slots.
    pub base_unread: u32,
    /// Skill families on this weapon ("ironflame's"...), counted by Vivification-type skills.
    #[serde(default)]
    pub families: Vec<String>,
}

impl GridWeapon {
    /// The same weapon with nothing but its stats.
    pub(crate) fn without_skills(&self) -> Self {
        Self {
            bonuses: vec![], fixed: vec![], key_slots: vec![], chosen: vec![], families: vec![], unread_skills: 0, base_unread: 0, ..self.clone()
        }
    }
}

impl GridWeapon {
    /// This weapon with the given key choices applied.
    pub fn with_choice(&self, chosen: Vec<usize>) -> GridWeapon {
        let mut w = self.clone();
        w.bonuses = self.fixed.clone();
        let mut unread = self.base_unread;
        for ((_, opts), &c) in self.key_slots.iter().zip(&chosen) {
            if let Some(o) = opts.get(c) {
                if o.bonuses.is_empty() {
                    unread += 1;
                }
                // Key skills don't stack with the same key on another weapon: tag them.
                let tag = format!("unique:{}", o.name.trim_end_matches(" II").trim_end_matches(" III"));
                w.bonuses.extend(o.bonuses.iter().cloned().map(|mut b| {
                    b.condition = Some(match b.condition.take() { Some(c) => format!("{c};{tag}"), None => tag.clone() });
                    b
                }));
            }
        }
        w.unread_skills = unread;
        w.chosen = chosen;
        w
    }

    /// Names of the chosen keys, e.g. ["Scandere Aggressio", "Fulgor Fortis"].
    pub fn key_names(&self) -> Vec<String> {
        self.key_slots.iter().zip(&self.chosen).filter_map(|((_, o), &c)| o.get(c).map(|k| k.name.clone())).collect()
    }
}

/// Highest weapon level at an uncap stage (SSR): 3★ 100, 4★ 150, 5★ 200, 6★ 250.
pub(crate) fn max_level(uncap: u32) -> i64 {
    match uncap { 0..=3 => 100, 4 => 150, 5 => 200, _ => 250 }
}

pub(crate) fn bonus_from_json(stat: &str, group: &str, json: &str, sl: u32, condition: Option<String>) -> Option<Bonus> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let cap = v.get("cap").and_then(|c| c.as_f64());
    if let Some(f) = v.get("formula").and_then(|f| f.as_str()) {
        return Some(Bonus { stat: stat.into(), group: group.into(), value: v["coefficient"].as_f64().unwrap_or(0.0), formula: Some(f.into()), condition, cap });
    }
    if let Some(flat) = v.get("value").and_then(|x| x.as_f64()) {
        return Some(Bonus { stat: stat.into(), group: group.into(), value: flat, formula: None, condition, cap });
    }
    let levels: Vec<f64> = v["levels"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
    let values: Vec<Option<f64>> = v["values"].as_array().map(|a| a.iter().map(|x| x.as_f64()).collect()).unwrap_or_default();
    value_at(&levels, &values, sl as f64).map(|val| Bonus { stat: stat.into(), group: group.into(), value: val, formula: None, condition, cap })
}

/// Fight and party context the grid is scored in.
#[derive(Debug, Clone)]
pub struct Context {
    pub element: Element,
    pub foe: Option<Element>,
    /// Party base ATK before weapons and summons (MC + character, roughly).
    pub base_atk: f64,
    pub summon_atk: f64,
    /// Current HP as a fraction of max, for Enmity and Stamina.
    pub hp: f64,
    /// Main and support summon aura bonuses, already resolved.
    pub auras: Vec<Bonus>,
    /// Weapon types the main character can use as the main weapon.
    pub main_types: Vec<String>,
    /// Enemy defence (10 = the party screen's estimate).
    pub enemy_def: f64,
    /// How much staying alive matters (0 = pure speed, ~0.35 = full auto).
    pub survival_weight: f64,
    /// Weapon specialties of each party member, when the party is known
    /// (specialty-locked boosts then count for the members who match).
    pub party_specialties: Vec<Vec<String>>,
    /// Races of each party member, in the same order. Empty while the party isn't known, and then
    /// nobody is taken to have a race.
    pub party_races: Vec<Vec<String>>,
    /// What the raid's bosses do to the party, for valuing utility.
    pub threats: Threats,
}

/// A raid's threats, each scaled to about 0 (none) .. 1.5 (heavy).
#[derive(Debug, Clone, Copy)]
pub struct Threats {
    pub debuff: f64,
    pub dispel: f64,
    pub burst: f64,
}

impl Default for Threats {
    /// Unknown raid: a middling amount of everything.
    fn default() -> Self {
        Threats { debuff: 0.5, dispel: 0.5, burst: 0.5 }
    }
}

/// The main boss's DEF from its wiki page (10, the common base, when not stated).
pub fn load_boss_def(game: &rusqlite::Connection, raid_id: &str) -> f64 {
    game.query_row("SELECT boss_def FROM raid_info WHERE raid_id = ?1", [raid_id], |r| r.get::<_, Option<f64>>(0))
        .ok().flatten().filter(|d| *d > 0.0).unwrap_or(10.0)
}

/// The threat profile the pipeline read from a raid's boss pages.
pub fn load_threats(game: &rusqlite::Connection, raid_id: &str) -> Threats {
    game.query_row("SELECT debuff, dispel, burst FROM raid_threats WHERE raid_id = ?1", [raid_id], |r| {
        let (d, x, b): (f64, f64, f64) = (r.get(0)?, r.get(1)?, r.get(2)?);
        // Raw counts -> 0..1.5: six debuff applications, three buffs stripped, three heavy attacks = "a lot".
        Ok(Threats { debuff: (d / 6.0).min(1.5), dispel: (x / 3.0).min(1.5), burst: (b / 3.0).min(1.5) })
    })
    .unwrap_or_default()
}

impl Context {
    /// Share of the party a specialty-locked boost reaches (a quarter if the party isn't known yet).
    pub fn share(&self, b: &LimitedBonus) -> f64 {
        // Without a party, one in four is taken to fit a specialty. A race is never assumed.
        if self.party_races.is_empty() && !b.races.is_empty() { return 0.0; }
        if self.party_specialties.is_empty() && self.party_races.is_empty() { return 0.25; }
        let size = self.party_specialties.len().max(self.party_races.len());
        let of = |list: &'_ [Vec<String>], n: usize| list.get(n).cloned().unwrap_or_default();
        let n = (0..size).filter(|&n| b.reaches(&of(&self.party_specialties, n), &of(&self.party_races, n))).count();
        n as f64 / size as f64
    }

    /// The same fight with this party, whose members decide what limited boosts reach.
    pub fn with_party(&self, party: &[&crate::party::Member]) -> Context {
        Context {
            party_specialties: party.iter().map(|m| m.specialty.clone()).collect(),
            party_races: party.iter().map(|m| m.race.clone()).collect(),
            ..self.clone()
        }
    }
}

/// A boost to ATK that only reaches some members. An empty list limits nothing, and with both
/// lists a member has to fit both.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LimitedBonus {
    /// Weapon specialties, one of which is needed.
    pub types: Vec<String>,
    /// Races, one of which is needed.
    pub races: Vec<String>,
    /// Which weapon of the grid it is from.
    pub weapon: usize,
    pub stat: String,
    pub group: String,
    pub value: f64,
    /// Share already counted in the grid's buckets.
    pub share: f64,
}

impl LimitedBonus {
    pub(crate) fn at(weapon: &GridWeapon, at: &LimitedAt) -> Self {
        let own = &weapon.bonuses[at.effect];
        let (types, races) = recipients(own);
        Self { types, races, weapon: at.weapon, stat: own.stat.clone(), group: own.group.clone(), value: at.value, share: at.share }
    }

    /// The name of its row in Details: the weapon, the races or specialty and the ATK total it would be in. The
    /// interface reads this form (`src/lib/stats.ts`), so it is part of the contract.
    pub fn race_label(&self, weapon: &str) -> String {
        let races: Vec<_> = self.races.iter().map(String::as_str).filter(|r| *r != crate::skill_text::MAIN_CHARACTER).collect();
        let who = if races.is_empty() { self.types.join("/") } else { races.join("/") };
        format!("{weapon} · {who} {} atk", self.group)
    }

    pub fn reaches(&self, specialties: &[String], races: &[String]) -> bool {
        reaches(&self.types, &self.races, specialties, races)
    }
}

/// Whether someone with these specialties and races gets a boost that needs one of each list.
fn reaches(types: &[String], needed_races: &[String], specialties: &[String], races: &[String]) -> bool {
    let fits = |needed: &[String], own: &[String]| needed.is_empty() || own.iter().any(|x| needed.contains(x));
    fits(types, specialties) && fits(needed_races, races)
}

/// Boosts of the types whose stacking is documented, %. Types multiply.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct ByType {
    pub normal: f64,
    pub omega: f64,
    pub ex: f64,
}

impl ByType {
    pub fn factor(&self) -> f64 {
        (1.0 + self.normal / 100.0) * (1.0 + self.omega / 100.0) * (1.0 + self.ex / 100.0)
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Breakdown {
    pub base_atk: f64,
    pub normal: f64,
    pub omega: f64,
    pub odious: f64,
    pub ex: f64,
    pub elemental: f64,
    /// Stamina and Enmity multiply with ATK of their type and with each other.
    pub stamina: ByType,
    pub enmity: ByType,
    pub double_attack: f64,
    pub triple_attack: f64,
    pub raw_per_hit: f64,
    pub capped_per_hit: f64,
    pub expected_hits: f64,
    /// Expected normal-attack damage per turn: what the optimizer maximises.
    pub per_turn: f64,
    pub unread_skills: u32,
    /// Bonus elemental damage on normal attacks (echo), %.
    pub echo: f64,
    /// Damage cap raised by, %.
    pub damage_cap: f64,
    /// Flat damage added to each hit after the cap.
    pub supplemental: f64,
    /// Final normal-attack damage amplified by, %.
    pub amplify: f64,
    /// The part of it that amplifies normal attacks only.
    pub normal_amplify: f64,
    /// Share of the boss's DEF ignored, %.
    pub def_ignore: f64,
    /// Critical hits: expected extra damage, %.
    pub crit: f64,
    /// Weapon skills boosted by weapons themselves (Exalto), % per group.
    pub weapon_boost_normal: f64,
    pub weapon_boost_omega: f64,
    /// Max HP boost from the grid, %.
    pub hp: f64,
    /// Flat max HP added by applicable summon auras, per ally.
    pub added_hp: f64,
    /// Boosts for some members only (counted in the buckets at `share`; members adjust).
    pub limited: Vec<LimitedBonus>,
    /// What the optimizer maximises: damage, weighted by survival when it matters.
    pub score: f64,
}

impl Breakdown {
    /// How much more ATK someone has with these limited boosts than with the grid's totals. `ex` is
    /// EX ATK of theirs from elsewhere, in percent. Only for boosts that no total counts a share of.
    pub fn gain<'a>(&self, own: impl Iterator<Item = &'a LimitedBonus>, ex: f64) -> f64 {
        self.gain_of(own.map(|b| (limited_total(&b.stat, &b.group), b.value)), ex)
    }

    /// The same by total.
    pub(crate) fn gain_of(&self, own: impl Iterator<Item = (Option<Total>, f64)>, ex: f64) -> f64 {
        let mut all = self.clone_totals();
        all.ex += ex;
        for (total, value) in own {
            if let Some(total) = total.and_then(|t| all.of(t)) { *total += value; }
        }
        all.factor() / self.clone_totals().factor()
    }

    fn clone_totals(&self) -> AtkTotals {
        AtkTotals { normal: self.normal, omega: self.omega, odious: self.odious, ex: self.ex, elemental: self.elemental, stamina: self.stamina, enmity: self.enmity }
    }
}

/// The totals that multiply into ATK.
struct AtkTotals { normal: f64, omega: f64, odious: f64, ex: f64, elemental: f64, stamina: ByType, enmity: ByType }
impl AtkTotals {
    fn of(&mut self, total: Total) -> Option<&mut f64> {
        Some(match total {
            Total::NormalAtk => &mut self.normal,
            Total::OmegaAtk => &mut self.omega,
            Total::OdiousAtk => &mut self.odious,
            Total::ExAtk => &mut self.ex,
            Total::Elemental => &mut self.elemental,
            Total::NormalStamina => &mut self.stamina.normal,
            Total::OmegaStamina => &mut self.stamina.omega,
            Total::ExStamina => &mut self.stamina.ex,
            Total::NormalEnmity => &mut self.enmity.normal,
            Total::OmegaEnmity => &mut self.enmity.omega,
            Total::ExEnmity => &mut self.enmity.ex,
            _ => return None,
        })
    }
    fn factor(&self) -> f64 {
        [self.normal, self.omega, self.odious, self.ex, self.elemental].iter().map(|p| 1.0 + p / 100.0).product::<f64>() * self.stamina.factor() * self.enmity.factor()
    }
}

/// Skill level a weapon reaches at its highest uncap.
pub fn skill_level_for_uncap(max_uncap: u32) -> u32 {
    match max_uncap {
        0..=3 => 10,
        4 => 15,
        5 => 20,
        _ => 25,
    }
}

fn value_at(levels: &[f64], values: &[Option<f64>], level: f64) -> Option<f64> {
    let pts: Vec<(f64, f64)> = levels.iter().zip(values).filter_map(|(l, v)| v.map(|v| (*l, v))).collect();
    let (first, last) = (pts.first()?, pts.last()?);
    if level <= first.0 {
        return Some(first.1);
    }
    for w in pts.windows(2) {
        let ((l1, v1), (l2, v2)) = (w[0], w[1]);
        if level >= l1 && level <= l2 {
            return Some(v1 + (v2 - v1) * (level - l1) / (l2 - l1));
        }
    }
    Some(last.1)
}

/// Loads every weapon of `element` (and element-less ones) with its readable skill numbers.
pub fn load_weapons(game: &Connection, element: Element) -> Result<Vec<GridWeapon>> {
    load_weapons_for(game, element, true)
}

/// The weapons that go further than this uncap, as they are at its highest level: their ATK there and
/// the skills unlocked by then. Leaves out those whose ATK there isn't published. Empty for packs
/// without these values.
pub(crate) fn load_weapons_at(game: &Connection, element: Element, uncap: u32) -> Result<Vec<GridWeapon>> {
    if !has_table(game, "equipment_stats")? { return Ok(vec![]); }
    load(game, element, true, Some(uncap), None)
}

/// [`load_weapons_at`] for a copy whose skills aren't at the highest level of that uncap.
pub(crate) fn load_weapons_with(game: &Connection, element: Element, uncap: u32, skill_level: u32) -> Result<Vec<GridWeapon>> {
    if !has_table(game, "equipment_stats")? { return Ok(vec![]); }
    load(game, element, true, Some(uncap), Some(skill_level))
}

/// Whether the pack has a table that came with version 9.
pub(crate) fn has_table(game: &Connection, name: &str) -> Result<bool> {
    Ok(game.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)", [name], |r| r.get(0))?)
}

/// Like [`load_weapons`]; with `same_element_only` false, weapons of every element are
/// loaded too (teams sometimes run off-element weapons for their element-free skills).
pub fn load_weapons_for(game: &Connection, element: Element, same_element_only: bool) -> Result<Vec<GridWeapon>> {
    load(game, element, same_element_only, None, None)
}

/// At the highest uncap, or `at` a lower one.
fn load(game: &Connection, element: Element, same_element_only: bool, at: Option<u32>, skill_level: Option<u32>) -> Result<Vec<GridWeapon>> {
    // Skills that unlock above this level aren't there yet.
    let reached = at.map_or(i64::MAX, max_level);
    let el = serde_json::to_value(element).unwrap().as_str().unwrap().to_string();
    let mut stmt = game.prepare(
        "SELECT id, name, weapon_type, COALESCE(atk_max, 0), max_uncap, series FROM weapons
         WHERE (?2 = 0 OR element = ?1 OR element = 'any') AND rarity = 'SSR' AND id NOT LIKE '%\\_%' ESCAPE '\\'",
    )?;
    let mut rows: Vec<(String, String, String, i64, i64, Option<String>)> = stmt
        .query_map(rusqlite::params![&el, same_element_only as i32], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<std::result::Result<_, _>>()?;
    if let Some(uncap) = at {
        let mut stats = game.prepare("SELECT id, atk FROM equipment_stats WHERE kind = 'weapon' AND uncap = ?1 AND atk > 0")?;
        let atk: HashMap<String, i64> = stats.query_map([uncap], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        rows.retain_mut(|w| match atk.get(&w.0).filter(|_| w.4 > i64::from(uncap)) {
            Some(n) => { (w.3, w.4) = (*n, uncap.into()); true }
            None => false,
        });
    }

    // The first level of each skill slot. A selectable one has no choice before that.
    let mut opens: HashMap<(String, u32), i64> = HashMap::new();
    if at.is_some() {
        let mut s = game.prepare("SELECT weapon_id, slot, MIN(unlock_level) FROM weapon_skills GROUP BY weapon_id, slot")?;
        for r in s.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))? { let (slot, level) = r?; opens.insert(slot, level); }
    }
    let mut skills: HashMap<String, (u32, u32)> = HashMap::new(); // weapon -> (skills, read)
    {
        let mut s = game.prepare(
            "SELECT ws.weapon_id, COUNT(*), SUM(EXISTS(SELECT 1 FROM effects e WHERE e.source_kind='weapon_skill'
               AND e.source_id = ws.weapon_id || ':' || ws.slot || ':' || ws.unlock_level))
             FROM weapon_skills ws
             WHERE ws.unlock_level <= ?1 AND (lower(coalesce(ws.icon,'')) NOT LIKE '%blank%'
                -- Ultima and Opus key slots: their effect depends on the key chosen, not modelled yet
                OR lower(coalesce(ws.description,'')) LIKE '%gauph key%' OR lower(coalesce(ws.description,'')) LIKE '%pendulum%')
             GROUP BY ws.weapon_id",
        )?;
        for r in s.query_map([reached], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, u32>(2)?)))? {
            let (id, total, read) = r?;
            skills.insert(id, (total, read));
        }
    }

    let mut effects: HashMap<String, Vec<(String, String, String, Option<String>, String)>> = HashMap::new();
    {
        let mut s = game.prepare(
            "SELECT source_id, stat, modifier_group, value_json, condition FROM effects WHERE source_kind = 'weapon_skill'",
        )?;
        for r in s.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?))
        })? {
            let (src, stat, group, json, cond) = r?;
            let weapon = src.split(':').next().unwrap_or("").to_string();
            effects.entry(weapon).or_default().push((src, stat, group, cond, json));
        }
    }

    // Skill names per weapon slot, to tell which skills summon auras and Exalto can boost.
    let mut slot_names: HashMap<(String, String), Vec<String>> = HashMap::new();
    // What each skill's text says, for the limits that its effects leave out.
    let mut texts: HashMap<String, String> = HashMap::new();
    {
        let mut s = game.prepare("SELECT weapon_id, slot, name, unlock_level, COALESCE(description, '') FROM weapon_skills")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, String>(4)?)))? {
            let (w, slot, name, unlock, text) = r?;
            if unlock > reached { continue; }
            texts.insert(format!("{w}:{slot}:{unlock}"), text);
            slot_names.entry((w, slot.to_string())).or_default().push(name);
        }
    }

    // Selectable skills: weapon -> slot -> key -> [(upgrade, unlock level, name)]
    let mut options: HashMap<String, HashMap<u32, HashMap<String, Vec<(i64, i64, String)>>>> = HashMap::new();
    {
        let mut s = game.prepare("SELECT weapon_id, ix, key, upgrade, unlock_level, name FROM weapon_skill_options")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, String>(5)?)))? {
            let (w, ix, key, up, lvl, name) = r?;
            options.entry(w).or_default().entry(ix).or_default().entry(key).or_default().push((up, lvl, name));
        }
    }
    let mut option_texts: HashMap<String, String> = HashMap::new();
    {
        let mut s = game.prepare("SELECT weapon_id||':'||ix||':'||key||':'||upgrade, COALESCE(description, '') FROM weapon_skill_options")?;
        for r in s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? { let (source, text) = r?; option_texts.insert(source, text); }
    }
    let mut option_effects: HashMap<String, Vec<(String, String, String, Option<String>)>> = HashMap::new();
    {
        let mut s = game.prepare("SELECT source_id, stat, modifier_group, value_json, condition FROM effects WHERE source_kind = 'weapon_option'")?;
        for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?)))? {
            let (src, stat, group, json, cond) = r?;
            option_effects.entry(src).or_default().push((stat, group, json, cond));
        }
    }
    let keep = |cond: &Option<String>| -> (bool, Option<String>) {
        let mut extra = None;
        let mut ok = true;
        if let Some(c) = cond {
            let mut others: Vec<&str> = Vec::new();
            for part in c.split(';') {
                if part.starts_with("element:") { ok &= part == format!("element:{el}"); } else { others.push(part); }
            }
            if !others.is_empty() { extra = Some(others.join(";")); }
        }
        (ok, extra)
    };

    let mut out = Vec::new();
    for (id, name, wtype, atk, uncap, series) in rows {
        let sl = skill_level.unwrap_or(skill_level_for_uncap(uncap as u32));
        // A skill that unlocks later replaces the one in the same slot: keep the latest per slot.
        let mut by_slot: HashMap<String, (i64, Vec<Bonus>)> = HashMap::new();
        let mut read: std::collections::BTreeSet<&str> = Default::default();
        for (src, stat, group, cond, json) in effects.get(&id).map(|v| v.as_slice()).unwrap_or(&[]) {
            let mut extra: Option<String> = None;
            if let Some(c) = cond {
                let mut ok = true;
                let mut others: Vec<&str> = Vec::new();
                for part in c.split(';') {
                    if part.starts_with("element:") {
                        ok &= part == format!("element:{el}");
                    } else {
                        others.push(part);
                    }
                }
                if !others.is_empty() {
                    extra = Some(others.join(";"));
                }
                if !ok {
                    continue;
                }
            }
            let mut parts = src.split(':');
            let (_, slot, unlock) = (parts.next(), parts.next().unwrap_or("0").to_string(), parts.next().unwrap_or("0").parse::<i64>().unwrap_or(0));
            if unlock > reached { continue; }
            let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
            let cap = v.get("cap").and_then(|c| c.as_f64());
            let bonus = if let Some(f) = v.get("formula").and_then(|f| f.as_str()) {
                Bonus { stat: stat.clone(), group: group.clone(), value: v["coefficient"].as_f64().unwrap_or(0.0), formula: Some(f.to_string()), condition: extra.clone(), cap }
            } else if let Some(flat) = v.get("value").and_then(|x| x.as_f64()) {
                Bonus { stat: stat.clone(), group: group.clone(), value: flat, formula: None, condition: extra.clone(), cap }
            } else {
                let levels: Vec<f64> = v["levels"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
                let values: Vec<Option<f64>> = v["values"].as_array().map(|a| a.iter().map(|x| x.as_f64()).collect()).unwrap_or_default();
                match value_at(&levels, &values, sl as f64) {
                    Some(val) => Bonus { stat: stat.clone(), group: group.clone(), value: val, formula: None, condition: extra.clone(), cap },
                    None => continue,
                }
            };
            let mut bonus = bonus;
            limit(&mut bonus, texts.get(src));
            element_unstated(&mut bonus, cond.as_deref(), texts.get(src));
            if !slot_names.get(&(id.clone(), slot.clone())).map_or(false, |ns| ns.iter().any(|n| boostable_family(n))) {
                mark_fixed(&mut bonus);
            }
            let e = by_slot.entry(slot).or_insert((unlock, Vec::new()));
            if unlock > e.0 {
                *e = (unlock, Vec::new());
            }
            if unlock == e.0 {
                e.1.push(bonus);
                read.insert(src.as_str());
            }
        }
        // What the texts of these skills state, unless the pack has it.
        for src in read {
            let mut parts = src.split(':').skip(1);
            let (slot, unlock) = (parts.next().unwrap_or("0"), parts.next().and_then(|n| n.parse::<i64>().ok()).unwrap_or(0));
            let Some(list) = by_slot.get_mut(slot).filter(|(latest, _)| *latest == unlock).map(|(_, b)| b) else { continue };
            for new in penalties(texts.get(src)) {
                if !list.iter().any(|b| b.stat == new.stat && b.value < 0.0) { list.push(new); }
            }
            if !list.iter().any(|b| b.stat == "atk" && b.group == "ex") {
                if let Some(new) = list.first().and_then(|b| ex_atk(texts.get(src), b)) { list.push(new); }
            }
        }
        let (total, read) = skills.get(&id).copied().unwrap_or((0, 0));
        // Selectable slots replace whatever fixed skill sat in that slot.
        let mut key_slots: Vec<(u32, Vec<KeyOption>)> = Vec::new();
        if let Some(slots) = options.get(&id) {
            let lvl_cap = max_level(uncap as u32);
            let mut ixs: Vec<&u32> = slots.keys().collect();
            ixs.sort();
            for ix in ixs {
                if opens.get(&(id.clone(), *ix)).is_some_and(|level| *level > reached) { continue; }
                by_slot.remove(&ix.to_string());
                let mut opts: Vec<KeyOption> = Vec::new();
                let mut keys: Vec<&String> = slots[ix].keys().collect();
                keys.sort_by_key(|k| k.trim_start_matches('a').parse::<u32>().unwrap_or(0));
                for key in keys {
                    let ups = &slots[ix][key];
                    // A copy counted below its own state keeps the skill the player stated, which its transcendence unlocked.
                    let later = || ups.iter().filter(|_| skill_level.is_some() && uncap == 5).min_by_key(|(u, _, _)| *u);
                    let Some((up, _, oname)) = ups.iter().filter(|(_, l, _)| *l <= lvl_cap).max_by_key(|(u, _, _)| *u).or_else(later) else { continue };
                    let mut bonuses = Vec::new();
                    let source = format!("{id}:{ix}:{key}:{up}");
                    for (stat, group, json, cond) in option_effects.get(&source).map(|v| v.as_slice()).unwrap_or(&[]) {
                        let (ok, extra) = keep(cond);
                        if ok {
                            if let Some(mut b) = bonus_from_json(stat, group, json, sl, extra) {
                                limit(&mut b, option_texts.get(&source));
                                if !boostable_family(oname) { mark_fixed(&mut b); }
                                bonuses.push(b);
                            }
                        }
                    }
                    if !bonuses.is_empty() {
                        for new in penalties(option_texts.get(&source)) {
                            if !bonuses.iter().any(|b| b.stat == new.stat && b.value < 0.0) { bonuses.push(new); }
                        }
                    }
                    opts.push(KeyOption { key: key.clone(), name: oname.clone(), bonuses });
                }
                if !opts.is_empty() {
                    key_slots.push((*ix, opts));
                }
            }
        }
        let fixed: Vec<Bonus> = by_slot.into_values().flat_map(|(_, b)| b).collect();
        let id_for_families = id.clone();
        let base_unread = total.saturating_sub(read).saturating_sub(key_slots.len() as u32);
        let w = GridWeapon {
            id, name, weapon_type: wtype, atk: atk as f64, skill_level: sl,
            bonuses: fixed.clone(), unread_skills: base_unread, series, fixed, chosen: vec![0; key_slots.len()],
            key_slots, base_unread,
            families: {
                let mut f: Vec<String> = slot_names.iter().filter(|((w, _), _)| *w == id_for_families).flat_map(|(_, ns)| ns.iter())
                    .filter_map(|n| { let l = n.to_lowercase(); FAMILIES.iter().find(|f| l.starts_with(**f)).map(|f| f.to_string()) }).collect();
                f.sort(); f.dedup(); f
            },
        };
        let chosen = w.chosen.clone();
        out.push(w.with_choice(chosen));
    }
    Ok(out)
}

/// Skill families that summon auras and Exalto-type skills boost: Optimus ("Fire's",
/// "Hellfire's", "Inferno's"...) and Omega ("Ironflame's", "Oceansoul's"...). Skills
/// without one (Ultima and Opus keys, most series skills) are never boosted.
pub(crate) const FAMILIES: [&str; 24] = [
    "fire's", "hellfire's", "inferno's", "water's", "tsunami's", "hoarfrost's", "earth's", "mountain's", "terra's",
    "wind's", "whirlwind's", "ventosus's", "light's", "thunder's", "zion's", "dark's", "hatred's", "oblivion's",
    "ironflame's", "oceansoul's", "lifetree's", "stormwyrm's", "knightcode's", "mistfall's",
];

pub(crate) fn omega_family(element: Element) -> Option<&'static str> {
    let index = match element {
        Element::Fire => 0, Element::Water => 1, Element::Earth => 2,
        Element::Wind => 3, Element::Light => 4, Element::Dark => 5, Element::Any => return None,
    };
    Some(FAMILIES[18 + index])
}

/// The three families whose Normal skills the element's Primal auras raise.
pub(crate) fn normal_families(element: Element) -> &'static [&'static str] {
    omega_family(element).and_then(|own| FAMILIES.iter().position(|f| *f == own)).map_or(&[], |n| &FAMILIES[(n - 18) * 3..(n - 17) * 3])
}

pub fn boostable_family(skill_name: &str) -> bool {
    let n = skill_name.to_lowercase();
    FAMILIES.iter().any(|f| n.starts_with(f))
}

/// Adds what the skill's text limits to the condition, for fixed and selectable skills alike.
pub(crate) fn limit(b: &mut Bonus, text: Option<&String>) {
    for part in crate::skill_text::limits(text.map_or("", String::as_str), &b.stat, b.value) {
        if b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p == part)) { continue; }
        b.condition = Some(match b.condition.take() { Some(c) => format!("{c};{part}"), None => part });
    }
}

/// The effects of what a skill's text takes away. Auras and skill levels don't change them.
pub(crate) fn penalties(text: Option<&String>) -> Vec<Bonus> {
    crate::skill_text::penalties(text.map_or("", String::as_str)).into_iter()
        .map(|(stat, value)| Bonus { stat: stat.into(), group: "other".into(), value, formula: None, condition: None, cap: None }).collect()
}

/// EX ATK that a skill's text states beside an effect the pack has, under that effect's condition.
pub(crate) fn ex_atk(text: Option<&String>, beside: &Bonus) -> Option<Bonus> {
    let value = crate::skill_text::ex_atk(text?)?;
    Some(Bonus { stat: "atk".into(), group: "ex".into(), value, formula: None, condition: beside.condition.clone(), cap: None })
}

/// The one effect that gives something, if there is a single one. Penalties don't change with the level.
pub(crate) fn only_gain(bonuses: &mut [Bonus]) -> Option<&mut Bonus> {
    let mut gains = bonuses.iter_mut().filter(|b| b.value >= 0.0);
    let first = gains.next()?;
    gains.next().is_none().then_some(first)
}

/// An effect for some races whose element is in the pack and not in its text. The pack took it from
/// the icon, where these skills have the race.
fn element_unstated(b: &mut Bonus, pack: Option<&str>, text: Option<&String>) {
    let limited = b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p.starts_with("race:")));
    let Some(element) = pack.and_then(|c| c.split(';').find_map(|p| p.strip_prefix("element:"))) else { return };
    if limited && !text.is_some_and(|t| t.to_lowercase().contains(element)) {
        b.condition = b.condition.take().map(|c| format!("{c};unclear"));
    }
}

/// Tags a Normal/Omega bonus as one auras and Exalto don't boost.
fn mark_fixed(b: &mut Bonus) {
    if b.group == "normal" || b.group == "omega" {
        b.condition = Some(match b.condition.take() { Some(c) => format!("{c};fixed"), None => "fixed".into() });
    }
}

/// The total that ATK, Stamina or Enmity of a group belongs to. Skills in one total add up and
/// totals multiply: Stamina and Enmity are no part of the ATK total of their type (gbf.wiki,
/// Damage Formula/Detailed Damage Formula; docs/p5-contract.md lists the other sources).
/// `None` if the group is unknown, or if no source says how it stacks: Odious Stamina and Enmity.
pub(crate) fn attack(stat: &str, group: &str) -> Option<Total> {
    Some(match (stat, group) {
        ("atk", "normal") => Total::NormalAtk,
        ("atk", "omega") => Total::OmegaAtk,
        ("atk", "odious") => Total::OdiousAtk,
        ("atk", "ex") => Total::ExAtk,
        ("stamina", "normal") => Total::NormalStamina,
        ("stamina", "omega") => Total::OmegaStamina,
        ("stamina", "ex") => Total::ExStamina,
        ("enmity", "normal") => Total::NormalEnmity,
        ("enmity", "omega") => Total::OmegaEnmity,
        ("enmity", "ex") => Total::ExEnmity,
        _ => return None,
    })
}

/// Stamina strength: (HP% / (coefficient - SL))^2.9 + 2.1, and nothing below 25% HP
/// (gbf.wiki, Template:Weapon Skills/Stamina).
fn stamina(coef: f64, sl: u32, hp: f64) -> f64 {
    if hp < 0.25 { return 0.0; }
    let sl = sl as f64;
    // Small skills (85.0, and 79.1 for Odious; the next one is 65.0) grow twice as fast from
    // skill level 11 on. They have no values above 15, so the last one stays.
    let small = coef > 75.0;
    let divisor = coef - match sl {
        _ if small && sl > 10.0 => 10.0 + 2.0 * (sl.min(15.0) - 10.0),
        _ if sl <= 15.0 => sl,
        _ if sl <= 20.0 => 15.0 + 0.4 * (sl - 15.0),
        _ => 17.0 + 0.34 * (sl - 20.0),
    };
    let divisor = if !small && sl > 20.0 && sl < 25.0 { divisor.floor() } else { divisor };
    (hp.min(1.0) * 100.0 / divisor).powf(2.9) + 2.1
}

/// Share of an Enmity skill's value that counts: (1 + 2 × missing HP) × missing HP
/// (gbf.wiki, Template:Weapon Skills/Enmity).
fn enmity(hp: f64) -> f64 {
    let missing = 1.0 - hp.clamp(0.0, 1.0);
    (1.0 + 2.0 * missing) * missing
}

/// Normal attacks: damage beyond each threshold is reduced (wiki, Damage Cap).
pub fn normal_soft_cap(raw: f64) -> f64 {
    const TIERS: [(f64, f64); 5] = [(300_000.0, 1.0), (400_000.0, 0.8), (500_000.0, 0.6), (600_000.0, 0.05), (f64::INFINITY, 0.01)];
    let (mut out, mut prev) = (0.0, 0.0);
    for (upper, keep) in TIERS {
        if raw <= prev {
            break;
        }
        out += (raw.min(upper) - prev) * keep;
        prev = upper;
    }
    out
}

pub(crate) fn applies_to_element(a: &Bonus, element: Element) -> bool {
    let element = match element {
        Element::Fire => "fire", Element::Water => "water", Element::Earth => "earth",
        Element::Wind => "wind", Element::Light => "light", Element::Dark => "dark", Element::Any => "any",
    };
    a.condition.as_deref().unwrap_or("").split(';').all(|part| {
        part.strip_prefix("element:").map_or(true, |els| els.split('|').any(|el| el == element))
    })
}

/// A total the evaluator adds effects to, in percent unless noted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Total {
    NormalAtk,
    OmegaAtk,
    ExAtk,
    OdiousAtk,
    NormalStamina,
    OmegaStamina,
    ExStamina,
    NormalEnmity,
    OmegaEnmity,
    ExEnmity,
    Elemental,
    Hp,
    AddedHp,
    DoubleAttack,
    TripleAttack,
    CriticalRate,
    /// Extra damage of a critical hit.
    CriticalDamage,
    DamageCap,
    BonusDamage,
    /// Flat damage.
    Supplemental,
    Amplify,
    DefIgnore,
    NormalBoost,
    OmegaBoost,
}

/// Why an effect the evaluator knows adds nothing here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Off {
    Element,
    Advantage,
    /// The boost to weapon skills is below what the skill asks for.
    SkillBoost,
    /// By a documented rule, another effect of the same kind counts instead.
    Weaker,
    /// Beyond the two bonus damage effects that count, while the side of each isn't known.
    SideUnknown,
    /// Only the strongest skill of this kind is read. Whether copies add up isn't evaluated.
    OthersNotRead,
    /// Nothing in the grid matches what it counts.
    NothingCounted,
    FullHp,
    /// No source says how it combines with the other boosts to ATK.
    StackingNotPublished,
    /// Changes critical hits, and the grid has no critical rate.
    NoCritical,
    /// Works only from the main weapon slot.
    NotMainWeapon,
    /// Reaches only the main character. The totals here stand for the whole party.
    MainCharacterOnly,
    /// Depends on something in battle that isn't known here, such as a status of the foe.
    Battle,
    /// The skill's text doesn't state this number.
    Unclear,
    /// The skill takes something away that no rule evaluates, so what it gives isn't counted either.
    Cost,
    /// Reaches only some members, and nothing here can tell which.
    Recipients,
}

/// Why an effect doesn't count from this place in the grid. The main weapon comes first.
/// `None` if the text limits nothing, or nothing that fails here.
pub(crate) fn placed(b: &Bonus, place: usize) -> Option<Off> {
    let condition = b.condition.as_deref()?;
    let has = |found: fn(&str) -> bool| condition.split(';').any(found);
    if place != 0 && has(|p| p == "main_weapon") { return Some(Off::NotMainWeapon); }
    if has(|p| p == "unclear") { return Some(Off::Unclear); }
    if has(|p| p.starts_with("battle:")) { return Some(Off::Battle); }
    if has(|p| p == "mc_only") { return Some(Off::MainCharacterOnly); }
    if has(|p| p.starts_with("cost:")) { return Some(Off::Cost); }
    if has(|p| p.starts_with("recipients:")) { return Some(Off::Recipients); }
    // Only ATK is worked out for each member.
    (b.stat != "atk" && has(|p| p.starts_with("race:") || p.starts_with("users:"))).then_some(Off::Recipients)
}

fn list_after(b: &Bonus, name: &str) -> Vec<String> {
    b.condition.as_deref().and_then(|c| c.split(';').find_map(|p| p.strip_prefix(name)))
        .map_or(vec![], |types| types.split('|').map(String::from).collect())
}

/// What became of one effect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Applied {
    /// Added this much, after boosts and before the total's own limit.
    Added(Total, f64),
    /// Adds this much for the members it reaches. The party isn't known here, so no total has it.
    Limited(Total, f64),
    Off(Off),
    /// The evaluator has no rule for it. This is not a zero.
    NoRule,
}

/// Follows an evaluation from inside, so that a report never has to work the rules out again.
/// Each effect is reported exactly once.
pub trait Trace {
    fn weapon(&mut self, _weapon: usize, _effect: usize, _what: Applied) {}
    fn aura(&mut self, _aura: usize, _what: Applied) {}
    /// A total: the part every character has, everything added to it, and what is left after its limit.
    fn total(&mut self, _total: Total, _base: f64, _sum: f64, _value: f64) {}
    fn gate(&mut self, _gate: Gate) {}
}
impl Trace for () {}

/// The setup that conditions are checked against.
#[derive(Debug, Clone, Copy)]
pub struct Gate {
    advantage: bool,
    /// The larger of the two boosts to weapon skills.
    boost: f64,
}

impl Gate {
    /// Why one part of a condition fails. `None` if it holds or isn't checked here.
    pub(crate) fn fails(&self, part: &str) -> Option<Off> {
        if part == "advantage" { return (!self.advantage).then_some(Off::Advantage); }
        part.strip_prefix("boost_at_least:")
            .is_some_and(|n| n.parse::<f64>().map_or(true, |n| !(self.boost >= n))).then_some(Off::SkillBoost)
    }
}

/// EX ATK that Voltage, Wrath and Grand Epic skills can reach together, in percent.
const SHARED_EX_LIMIT: f64 = 80.0;

/// The first weapon of `grid` is the main weapon.
pub fn evaluate(grid: &[&GridWeapon], ctx: &Context) -> Breakdown {
    trace(grid, ctx, &mut ())
}

/// [`evaluate`], reporting what each effect did.
pub fn trace(grid: &[&GridWeapon], ctx: &Context, t: &mut impl Trace) -> Breakdown {
    let read: Vec<_> = grid.iter().map(|w| Ready::read(w, ctx)).collect();
    let auras: Vec<_> = ctx.auras.iter().map(|a| ReadyAura::read(a, ctx)).collect();
    let mut work = Work::default();
    let mut b = add_up(&read.iter().collect::<Vec<_>>(), &auras, &Fight::of(ctx), t, &mut work);
    b.limited = work.limited.iter().map(|l| LimitedBonus::at(grid[l.weapon], l)).collect();
    b
}

/// Weapon specialties and races that an effect is limited to. "users:" is a specialty whose members get
/// the whole amount, like a race. Nothing is assumed about who has it.
fn recipients(b: &Bonus) -> (Vec<String>, Vec<String>) {
    let users = list_after(b, "users:");
    (if users.is_empty() { list_after(b, "specialty:") } else { users }, list_after(b, "race:"))
}

/// The numbers of a fight that the sums need.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fight {
    advantage: bool,
    /// Party base ATK and that of the summons.
    atk: f64,
    enemy_def: f64,
    survival_weight: f64,
}

impl Fight {
    pub(crate) fn of(ctx: &Context) -> Self {
        Self { advantage: has_advantage(ctx), atk: ctx.base_atk + ctx.summon_atk, enemy_def: ctx.enemy_def, survival_weight: ctx.survival_weight }
    }

    pub(crate) fn with_atk(self, atk: f64) -> Self { Self { atk, ..self } }
}

fn has_advantage(ctx: &Context) -> bool {
    matches!((ctx.foe, ctx.element.advantage()), (Some(f), Some(strong)) if f == strong)
}

/// The parts of a condition that the element, the foe and the boosts to weapon skills decide.
#[derive(Debug, Clone, Copy)]
struct Needs {
    /// The boost in percent it asks for before anything in `off` fails.
    boost: f64,
    /// What fails whatever the grid is.
    off: Option<Off>,
}

impl Needs {
    fn read(b: &Bonus, ctx: &Context) -> Self {
        let mut needs = Needs { boost: f64::NEG_INFINITY, off: None };
        if !applies_to_element(b, ctx.element) { return Needs { off: Some(Off::Element), ..needs }; }
        // With an endless boost only the other parts can fail, and with none every boost does.
        let (most, none) = (Gate { advantage: has_advantage(ctx), boost: f64::INFINITY },
            Gate { advantage: true, boost: f64::NEG_INFINITY });
        for part in b.condition.as_deref().unwrap_or("").split(';') {
            needs.off = most.fails(part);
            if needs.off.is_some() { break; }
            if none.fails(part).is_some() {
                needs.boost = needs.boost.max(part.rsplit(':').next().and_then(|n| n.parse().ok()).unwrap_or(f64::INFINITY));
            }
        }
        needs
    }

    fn fails(&self, boost: f64) -> Option<Off> { if boost < self.boost { Some(Off::SkillBoost) } else { self.off } }
}

/// What the sums do with an effect.
#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    /// Boosts weapon skills. Counted before everything else.
    Boost(Total),
    Add(Total),
    /// Amplifies normal attacks only.
    NormalAmplify,
    CriticalDamage,
    BonusDamage,
    Off(Off),
    /// ATK for each weapon of a type, up to a limit shared by all such skills.
    PerWeapon,
    /// A total for each weapon that `counts` names.
    PerType(Total),
    NoRule,
}

#[derive(Debug, Clone)]
struct Effect<'a> {
    /// Its place among the weapon's effects.
    at: usize,
    what: What,
    /// As the pack has it.
    own: f64,
    /// Before boosts to weapon skills.
    value: f64,
    /// Which boost raises it.
    raised: Option<Total>,
    needs: Needs,
    /// Why it doesn't count from the main weapon slot, and from another.
    placed: [Option<Off>; 2],
    /// Only the strongest with the same tag and stat counts.
    unique: Option<(&'a str, &'a str)>,
    /// Reaches only some members: their share, or `None` if nothing is assumed about who they are.
    limited: Option<Option<f64>>,
    /// "weapon_type:sabre" or "family:ironflame's", for `PerWeapon` and `PerType`.
    counts: &'a str,
    cap: f64,
}

/// A weapon whose effects were read for one fight. Reading takes far longer than adding up, so whoever compares
/// many grids reads each weapon once.
#[derive(Debug, Clone)]
pub(crate) struct Ready<'a> {
    weapon: &'a GridWeapon,
    effects: Vec<Effect<'a>>,
    /// Whether any effect is `unique`.
    unique: bool,
    /// Whether nothing on it can change what other weapons do, or has to look at them first.
    plain: bool,
    /// For effects that reach only some members: the weapon types and races they reach, and their total.
    recipients: Vec<(usize, (Vec<String>, Vec<String>, Option<Total>))>,
}

impl<'a> Ready<'a> {
    pub(crate) fn read(weapon: &'a GridWeapon, ctx: &Context) -> Self {
        let effects: Vec<_> = weapon.bonuses.iter().enumerate().map(|(at, b)| Effect::read(at, b, weapon, ctx)).collect();
        let recipients = effects.iter().filter(|e| e.limited.is_some()).map(|e| {
            let b = &weapon.bonuses[e.at];
            let (types, races) = recipients(b);
            (e.at, (types, races, limited_total(&b.stat, &b.group)))
        }).collect();
        let plain = effects.iter().all(|e| e.unique.is_none() && !matches!(e.what, What::Boost(_) | What::PerType(_)));
        Self { weapon, recipients, plain, unique: effects.iter().any(|e| e.unique.is_some()), effects }
    }

    /// An empty place.
    pub(crate) fn nothing() -> Self {
        static NOTHING: std::sync::LazyLock<GridWeapon> = std::sync::LazyLock::new(|| GridWeapon {
            id: String::new(), name: String::new(), weapon_type: String::new(), atk: 0.0, skill_level: 0, bonuses: vec![], unread_skills: 0, series: None,
            fixed: vec![], key_slots: vec![], chosen: vec![], base_unread: 0, families: vec![],
        });
        Self { weapon: &NOTHING, effects: vec![], unique: false, plain: true, recipients: vec![] }
    }

    /// The same without effects that add nothing in any grid. For comparing grids, where nobody asks what became of them.
    pub(crate) fn lean(weapon: &'a GridWeapon, ctx: &Context) -> Self {
        let mut read = Self::read(weapon, ctx);
        read.effects.retain(|e| e.placed.iter().any(Option::is_none) && match e.what {
            What::Boost(_) => true,
            _ if e.needs.off.is_some() => false,
            What::Off(_) | What::NoRule => e.limited.is_some(),
            _ => true,
        });
        read
    }

    /// The total that an effect for some members belongs to, by its place among the weapon's effects.
    pub(crate) fn limited_total(&self, effect: usize) -> Option<Total> {
        self.limited(effect).2
    }

    /// Whether an effect for some members reaches this one.
    pub(crate) fn reaches(&self, effect: usize, types: &[String], races: &[String]) -> bool {
        let (own_types, own_races, _) = self.limited(effect);
        reaches(own_types, own_races, types, races)
    }

    fn limited(&self, effect: usize) -> &(Vec<String>, Vec<String>, Option<Total>) {
        &self.recipients.iter().find(|(at, _)| *at == effect).expect("only asked for limited effects").1
    }
}

fn limited_total(stat: &str, group: &str) -> Option<Total> {
    if (stat, group) == ("atk", "elemental") { Some(Total::Elemental) } else { attack(stat, group) }
}

/// The boost to weapon skills that an effect or aura gives.
fn boosts(x: &Bonus, element: Element) -> Option<Total> {
    match (x.stat.as_str(), x.group.as_str()) {
        ("aura_boost", "normal") if applies_to_element(x, element) => Some(Total::NormalBoost),
        ("aura_boost", "omega") if applies_to_element(x, element) => Some(Total::OmegaBoost),
        _ => None,
    }
}

impl<'a> Effect<'a> {
    fn read(at: usize, b: &'a Bonus, w: &GridWeapon, ctx: &Context) -> Self {
        let part = |found: &dyn Fn(&str) -> bool| b.condition.as_deref().and_then(|c| c.split(';').find(|p| found(p)));
        let raised = if part(&|p| p == "fixed").is_some() { None } else {
            match b.group.as_str() { "normal" => Some(Total::NormalBoost), "omega" => Some(Total::OmegaBoost), _ => None }
        };
        let (types, races) = recipients(b);
        let exact = !races.is_empty() || !list_after(b, "users:").is_empty();
        let limited = (!types.is_empty() || !races.is_empty()).then(|| (!(exact && ctx.party_races.is_empty()))
            .then(|| ctx.share(&LimitedBonus { types, races, ..Default::default() })));
        let mut counts = "";
        let what = match (b.stat.as_str(), b.group.as_str()) {
            ("atk", "elemental") if exact => What::Add(Total::Elemental),
            (stat @ ("atk" | "stamina" | "enmity"), group) => {
                // A Stamina number without its formula is only known at full HP.
                let known = stat != "stamina" || b.formula.is_some() || ctx.hp >= 1.0;
                if group == "odious" && stat != "atk" { What::Off(Off::StackingNotPublished) } else {
                    match attack(stat, group).filter(|_| known) {
                        None => What::NoRule,
                        Some(_) if stat == "enmity" && ctx.hp >= 1.0 => What::Off(Off::FullHp),
                        Some(total) => What::Add(total),
                    }
                }
            }
            ("double_attack_rate", _) => What::Add(Total::DoubleAttack),
            ("triple_attack_rate", _) => What::Add(Total::TripleAttack),
            ("hp", _) => What::Add(Total::Hp),
            ("critical_rate", _) => What::Add(Total::CriticalRate),
            ("crit_damage", _) => What::CriticalDamage,
            ("echo", _) => What::BonusDamage,
            ("damage_cap", _) => What::Add(Total::DamageCap),
            ("supplemental", _) => What::Add(Total::Supplemental),
            ("normal_amp", _) => What::NormalAmplify,
            ("damage_amp", _) => What::Add(Total::Amplify),
            ("def_ignore", _) => What::Add(Total::DefIgnore),
            (stat @ ("atk_per_type" | "cap_per_type" | "hp_per_type" | "da_per_type" | "ta_per_type"), _) => {
                match part(&|p| p.starts_with("weapon_type:") || p.starts_with("family:")) {
                    None => What::NoRule,
                    Some(c) => {
                        counts = c;
                        match stat {
                            "atk_per_type" if c.starts_with("weapon_type:") => What::PerWeapon,
                            "atk_per_type" => What::PerType(Total::ExAtk),
                            "cap_per_type" => What::PerType(Total::DamageCap),
                            "hp_per_type" => What::PerType(Total::Hp),
                            "da_per_type" => What::PerType(Total::DoubleAttack),
                            _ => What::PerType(Total::TripleAttack),
                        }
                    }
                }
            }
            _ => What::NoRule,
        };
        Self {
            at, own: b.value,
            // Boosts to weapon skills count first, wherever nothing about the place stops them.
            what: boosts(b, ctx.element).map_or(what, What::Boost),
            value: match (b.stat.as_str(), b.formula.as_deref()) {
                (_, Some("stamina")) => stamina(b.value, w.skill_level, ctx.hp),
                ("enmity", _) => b.value * enmity(ctx.hp),
                _ => b.value,
            },
            raised, needs: Needs::read(b, ctx), placed: [placed(b, 0), placed(b, 1)],
            unique: part(&|p| p.starts_with("unique:")).map(|tag| (tag, b.stat.as_str())),
            limited, counts, cap: b.cap.unwrap_or(80.0),
        }
    }

    fn counts(&self, w: &GridWeapon) -> bool {
        match self.counts.split_once(':') {
            Some(("weapon_type", t)) => w.weapon_type == t,
            Some(("family", f)) => w.families.iter().any(|x| x == f),
            _ => false,
        }
    }
}

/// An aura read for one fight.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReadyAura { what: What, value: f64, needs: Needs }

impl ReadyAura {
    pub(crate) fn read(a: &Bonus, ctx: &Context) -> Self {
        let what = boosts(a, ctx.element).map_or_else(|| match (a.stat.as_str(), a.group.as_str()) {
            ("atk", "normal") => What::Add(Total::NormalAtk),
            ("atk", "elemental") => What::Add(Total::Elemental),
            ("damage_cap", _) => What::Add(Total::DamageCap),
            ("added_hp", "other") => What::Add(Total::AddedHp),
            _ => What::NoRule,
        }, What::Boost);
        Self { what, value: a.value, needs: Needs::read(a, ctx) }
    }
}

/// An effect that reaches only some members, by its place in the grid.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LimitedAt {
    pub weapon: usize,
    pub effect: usize,
    pub value: f64,
    /// Share already counted in the grid's totals.
    pub share: f64,
}

/// Lists that adding up fills. Reusing them saves most of what a grid would allocate.
#[derive(Default)]
pub(crate) struct Work {
    /// Filled for the caller.
    pub limited: Vec<LimitedAt>,
    /// The first effect of each tag and stat, the strongest value, and whether it was counted.
    unique: Vec<((usize, usize), f64, bool)>,
    echoes: Vec<(f64, (usize, usize))>,
    crit_skills: Vec<(usize, usize, f64)>,
    per_type: Vec<PerType>,
}

/// Skills that count the same weapons for the same total.
struct PerType {
    total: Total,
    first: (usize, usize),
    per: f64,
    cap: f64,
    /// Every such skill, with the one that counts last.
    skills: Vec<(usize, usize)>,
}

/// What the grid adds up to. `Sums` is the only place that knows how effects stack.
pub(crate) fn add_up(grid: &[&Ready], auras: &[ReadyAura], fight: &Fight, t: &mut impl Trace, work: &mut Work) -> Breakdown {
    let mut sums = Sums::start(grid, auras, fight, t, work);
    for i in 0..grid.len() { sums.add(grid, i, t, work); }
    sums.finish(grid, auras, fight, t, work)
}

/// A grid with one open place, added up as far as that goes. Putting a weapon there takes far less than adding up
/// the whole grid, for those that change nothing about what the others do.
#[derive(Default)]
pub(crate) struct Open {
    place: usize,
    sums: Sums,
    work: Work,
    /// How many entries of its lists are from the other weapons.
    limited: usize,
    echoes: usize,
    /// What the other weapons count, if that can change what they do.
    counted: Vec<(usize, usize)>,
}

impl Open {
    /// The open place holds `Ready::nothing`.
    pub(crate) fn new(grid: &[&Ready], place: usize, auras: &[ReadyAura], fight: &Fight) -> Self {
        let mut work = Work::default();
        let mut sums = Sums::start(grid, auras, fight, &mut (), &mut work);
        for i in 0..grid.len() { sums.add(grid, i, &mut (), &mut work); }
        let counted = grid.iter().enumerate().flat_map(|(i, w)| w.effects.iter().enumerate().filter(|(_, x)| x.what == What::PerWeapon).map(move |(j, _)| (i, j))).collect();
        Self { place, sums, limited: work.limited.len(), echoes: work.echoes.len(), work, counted }
    }

    /// The grid with its open place taken, and the effects that reach only some members. `None` if that takes `add_up`.
    /// The effects add up in another order, so the last digits can differ from it.
    pub(crate) fn with(&mut self, grid: &[&Ready], auras: &[ReadyAura], fight: &Fight) -> Option<(Breakdown, &[LimitedAt])> {
        let new = grid[self.place];
        if !new.plain || self.counted.iter().any(|(i, j)| grid[*i].effects[*j].counts(new.weapon)) { return None; }
        self.work.limited.truncate(self.limited);
        self.work.echoes.truncate(self.echoes);
        self.work.crit_skills.clear();
        let mut sums = self.sums.clone();
        sums.add(grid, self.place, &mut (), &mut self.work);
        Some((sums.finish(grid, auras, fight, &mut (), &mut self.work), &self.work.limited))
    }
}

/// Everything that adding up keeps track of, besides the lists in `Work`.
#[derive(Clone, Default)]
struct Sums {
    b: Breakdown,
    normal_boost: f64,
    omega_boost: f64,
    /// Skills that only switch on at a high enough Omega/Optimus/Taboo boost.
    top_boost: f64,
    normal: f64,
    omega: f64,
    odious: f64,
    ex: f64,
    da: f64,
    ta: f64,
    crit_rate: f64,
    crit_amp: f64,
    amp: f64,
    /// Voltage and Wrath: ATK for each weapon of a type, and what the copies add up to.
    per_weapon_ex: f64,
    hp: f64,
    hp_cut: f64,
}

/// Index in `Effect::placed`.
fn slot(i: usize) -> usize { usize::from(i != 0) }

impl Sums {
    /// What has to be known about the whole grid before any effect counts.
    fn start(grid: &[&Ready], auras: &[ReadyAura], fight: &Fight, t: &mut impl Trace, work: &mut Work) -> Self {
        let Work { limited, unique, echoes, crit_skills, per_type, .. } = work;
        limited.clear(); unique.clear(); echoes.clear(); crit_skills.clear(); per_type.clear();
        let mut b = Breakdown::default();
        // Weapon skills are boosted by summon auras and by Exalto-type weapon skills.
        for (i, w) in grid.iter().enumerate() {
            for x in &w.effects {
                let What::Boost(total) = x.what else { continue };
                if x.placed[slot(i)].is_some() { continue; }
                if total == Total::NormalBoost { b.weapon_boost_normal += x.value } else { b.weapon_boost_omega += x.value }
                t.weapon(i, x.at, Applied::Added(total, x.value));
            }
        }
        let boost = |total: Total| auras.iter().filter(|a| a.what == What::Boost(total)).map(|a| a.value).sum::<f64>() / 100.0;
        let from_weapons = (b.weapon_boost_normal, b.weapon_boost_omega);
        // Exalto boosts stack across copies up to their caps (wiki: Optimus 90%, Omega 100%).
        b.weapon_boost_normal = b.weapon_boost_normal.min(90.0);
        b.weapon_boost_omega = b.weapon_boost_omega.min(100.0);
        let from_auras = (boost(Total::NormalBoost), boost(Total::OmegaBoost));
        let (normal_boost, omega_boost) = (from_auras.0 + b.weapon_boost_normal / 100.0, from_auras.1 + b.weapon_boost_omega / 100.0);
        t.total(Total::NormalBoost, 0.0, from_auras.0 * 100.0 + from_weapons.0, normal_boost * 100.0);
        t.total(Total::OmegaBoost, 0.0, from_auras.1 * 100.0 + from_weapons.1, omega_boost * 100.0);
        let top_boost = normal_boost.max(omega_boost) * 100.0;
        t.gate(Gate { advantage: fight.advantage, boost: top_boost });
        // Key skills (Ultima keys, Opus pendulums/chains) of the same name don't stack:
        // only the strongest copy of each counts.
        for (i, w) in grid.iter().enumerate().filter(|(_, w)| w.unique) {
            for (j, x) in w.effects.iter().enumerate() {
                let Some(key) = x.unique else { continue };
                if x.needs.fails(top_boost).or(x.placed[slot(i)]).is_some() { continue; }
                let own = x.own;
                match unique.iter_mut().find(|((i, j), ..)| grid[*i].effects[*j].unique == Some(key)) {
                    Some(best) => best.1 = best.1.max(own),
                    None => unique.push(((i, j), own, false)),
                }
            }
        }
        Self { b, normal_boost, omega_boost, top_boost, ..Self::default() }
    }

    /// Counts the effects of one weapon.
    fn add(&mut self, grid: &[&Ready], i: usize, t: &mut impl Trace, work: &mut Work) {
        let Work { limited, unique, echoes, crit_skills, per_type, .. } = work;
        let Self { b, normal_boost, omega_boost, top_boost, normal, omega, odious, ex, da, ta, crit_rate, crit_amp, amp, per_weapon_ex, hp, hp_cut } = self;
        let (normal_boost, omega_boost, top_boost) = (*normal_boost, *omega_boost, *top_boost);
        let w = grid[i];
        b.unread_skills += w.weapon.unread_skills;
        for (j, x) in w.effects.iter().enumerate() {
            let here = x.placed[slot(i)];
            // Boosts to weapon skills are counted above.
            if matches!(x.what, What::Boost(_)) && here.is_none() { continue; }
            if let Some(why) = x.needs.fails(top_boost).or(here) {
                t.weapon(i, x.at, Applied::Off(why));
                continue;
            }
            if x.unique.is_some() {
                let best = unique.iter_mut().find(|((i, j), ..)| grid[*i].effects[*j].unique == x.unique).expect("counted above");
                if x.own < best.1 || best.2 {
                    t.weapon(i, x.at, Applied::Off(Off::Weaker));
                    continue;
                }
                best.2 = true;
            }
            let mut v = x.value * match x.raised {
                Some(Total::NormalBoost) => 1.0 + normal_boost,
                Some(_) => 1.0 + omega_boost,
                None => 1.0,
            };
            let mut whole = None;
            if let Some(share) = x.limited {
                if share.is_none() { whole = Some(v); }
                let share = share.unwrap_or(0.0);
                limited.push(LimitedAt { weapon: i, effect: x.at, value: v, share });
                v *= share;
            }
            let added = |total, v| whole.map_or(Applied::Added(total, v), |v| Applied::Limited(total, v));
            match x.what {
                What::Add(total) => {
                    *match total {
                        Total::Elemental => &mut b.elemental,
                        Total::NormalAtk => normal,
                        Total::OmegaAtk => omega,
                        Total::OdiousAtk => odious,
                        Total::NormalStamina => &mut b.stamina.normal,
                        Total::OmegaStamina => &mut b.stamina.omega,
                        Total::ExStamina => &mut b.stamina.ex,
                        Total::NormalEnmity => &mut b.enmity.normal,
                        Total::OmegaEnmity => &mut b.enmity.omega,
                        Total::ExEnmity => &mut b.enmity.ex,
                        Total::DoubleAttack => da,
                        Total::TripleAttack => ta,
                        Total::Hp if v < 0.0 => hp_cut,
                        Total::Hp => hp,
                        Total::CriticalRate => crit_rate,
                        Total::DamageCap => &mut b.damage_cap,
                        Total::Supplemental => &mut b.supplemental,
                        Total::Amplify => amp,
                        Total::DefIgnore => &mut b.def_ignore,
                        _ => ex,
                    } += v;
                    t.weapon(i, x.at, added(total, v));
                }
                What::NormalAmplify => {
                    *amp += v;
                    b.normal_amplify += v;
                    t.weapon(i, x.at, added(Total::Amplify, v));
                }
                What::CriticalDamage => {
                    *crit_amp += v;
                    crit_skills.push((i, x.at, v));
                }
                What::BonusDamage => echoes.push((v, (i, x.at))),
                What::Off(why) => t.weapon(i, x.at, Applied::Off(why)),
                What::PerWeapon => {
                    // "Multiple copies of this skill stack additively up to a maximum of 80%", and
                    // "Voltage, Wrath, and Grand Epic weapon skills all share the same cap"
                    // (gbf.wiki, Template:WpnSkillVoltage and WpnSkillWrath). Ten weapons at most.
                    let v = x.own * grid.iter().filter(|w| x.counts(w.weapon)).take(10).count() as f64;
                    if v > 0.0 {
                        *per_weapon_ex += v;
                        t.weapon(i, x.at, added(Total::ExAtk, v));
                    } else { t.weapon(i, x.at, Applied::Off(Off::NothingCounted)) }
                }
                What::PerType(total) => {
                    let known = per_type.iter().position(|p| p.total == total && grid[p.first.0].effects[p.first.1].counts == x.counts);
                    let known = known.unwrap_or_else(|| {
                        per_type.push(PerType { total, first: (i, j), per: 0.0, cap: x.cap, skills: Vec::new() });
                        per_type.len() - 1
                    });
                    let e = &mut per_type[known];
                    // Only the strongest skill of a kind counts here, per weapon counted. The
                    // source doesn't say whether copies of the rest add up.
                    let last = e.skills.len().saturating_sub(1);
                    if x.own > e.per { e.per = x.own; e.skills.push((i, x.at)) } else { e.skills.insert(last, (i, x.at)) }
                }
                What::NoRule | What::Boost(_) => t.weapon(i, x.at, Applied::NoRule),
            }
        }
    }

    /// The totals, with what counts weapons, the auras and every limit.
    fn finish(self, grid: &[&Ready], auras: &[ReadyAura], fight: &Fight, t: &mut impl Trace, work: &mut Work) -> Breakdown {
        let Work { echoes, crit_skills, per_type, .. } = work;
        let Self { mut b, top_boost, mut normal, omega, odious, mut ex, mut da, mut ta, crit_rate, crit_amp, amp, per_weapon_ex, mut hp, hp_cut, .. } = self;
        for p in per_type.iter() {
            let first = &grid[p.first.0].effects[p.first.1];
            let count = grid.iter().filter(|w| first.counts(w.weapon)).count() as f64;
            let v = (p.per * count.min(10.0)).min(p.cap);
            *match p.total {
                Total::ExAtk => &mut ex,
                Total::DamageCap => &mut b.damage_cap,
                Total::Hp => &mut hp,
                Total::DoubleAttack => &mut da,
                _ => &mut ta,
            } += v;
            for (n, &(i, j)) in p.skills.iter().rev().enumerate() {
                t.weapon(i, j, match n {
                    _ if count <= 0.0 => Applied::Off(Off::NothingCounted),
                    0 => Applied::Added(p.total, v),
                    _ => Applied::Off(Off::OthersNotRead),
                });
            }
        }
        let per_weapon_over = (per_weapon_ex - SHARED_EX_LIMIT).max(0.0);
        ex += per_weapon_ex - per_weapon_over;
        for &(i, j, v) in crit_skills.iter() {
            t.weapon(i, j, if crit_rate > 0.0 { Applied::Added(Total::CriticalDamage, v) } else { Applied::Off(Off::NoCritical) });
        }
        for (i, a) in auras.iter().enumerate() {
            if let What::Boost(total) = a.what {
                t.aura(i, Applied::Added(total, a.value));
                continue;
            }
            if let Some(why) = a.needs.fails(top_boost) {
                t.aura(i, Applied::Off(why));
                continue;
            }
            let (total, sum) = match a.what {
                What::Add(Total::NormalAtk) => (Total::NormalAtk, &mut normal),
                What::Add(Total::Elemental) => (Total::Elemental, &mut b.elemental),
                What::Add(Total::DamageCap) => (Total::DamageCap, &mut b.damage_cap),
                What::Add(Total::AddedHp) => (Total::AddedHp, &mut b.added_hp),
                _ => {
                    t.aura(i, Applied::NoRule);
                    continue;
                }
            };
            *sum += a.value;
            t.aura(i, Applied::Added(total, a.value));
        }
        let advantage = if fight.advantage { 50.0 } else { 0.0 };
        b.elemental += advantage;
        b.normal = normal;
        b.omega = omega;
        b.odious = odious;
        b.ex = ex;
        let (all_cap, all_ignore) = (b.damage_cap, b.def_ignore);
        b.damage_cap = b.damage_cap.min(20.0 + 50.0); // weapon DMG cap tops out; summons/others add on top (rough)
        b.def_ignore = b.def_ignore.min(50.0);
        b.amplify = amp;
        // Base critical hits deal +50%; Stratagem-type skills amplify that.
        b.crit = crit_rate.min(100.0) / 100.0 * (50.0 + crit_amp);
        // Base rates from the wiki: DA 6.5%, TA 3%. That penalties stop at 0 is an assumption.
        b.double_attack = (6.5 + da).clamp(0.0, 75.0);
        b.triple_attack = (3.0 + ta).clamp(0.0, 75.0);
        b.base_atk = fight.atk + grid.iter().map(|w| w.weapon.atk).sum::<f64>();
        let mult = |p: f64| 1.0 + p / 100.0;
        let def = fight.enemy_def.max(1.0) * (1.0 - b.def_ignore / 100.0);
        let raw = b.base_atk * mult(normal) * mult(omega) * mult(odious) * mult(ex) * b.stamina.factor() * b.enmity.factor()
            * mult(b.elemental) * mult(b.crit) / def.max(1.0);
        b.raw_per_hit = raw;
        let cap = mult(b.damage_cap);
        b.capped_per_hit = normal_soft_cap(raw / cap) * cap * mult(b.amplify) + b.supplemental;
        let (pta, pda) = (b.triple_attack / 100.0, b.double_attack / 100.0);
        b.expected_hits = 3.0 * pta + 2.0 * (1.0 - pta) * pda + (1.0 - pta) * (1.0 - pda);
        // Weapon bonus damage doesn't add up: passive effects sit on an A side or a B side and
        // only the strongest of each applies (gbf.wiki, Bonus Damage). Which side a weapon is on
        // isn't published, so the two strongest count: the best case, two different sides.
        // `Open` still needs the order, so this sorts a copy.
        let mut echoes = echoes.clone();
        echoes.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        b.echo = echoes.iter().take(2).map(|e| e.0).sum();
        for (n, &(v, (i, j))) in echoes.iter().enumerate() {
            t.weapon(i, j, if n < 2 { Applied::Added(Total::BonusDamage, v) } else { Applied::Off(Off::SideUnknown) });
        }
        b.per_turn = b.capped_per_hit * b.expected_hits * mult(b.echo);
        // Staying alive on full auto: max HP counts, with diminishing returns past +80%.
        let all_hp = hp + hp_cut;
        // "HP cut is additive between weapons and caps at 70%" (gbf.wiki, Template:Weapon Skills/Tyranny).
        let hp = hp + hp_cut.max(-70.0);
        b.hp = hp;
        b.score = b.per_turn * (1.0 + fight.survival_weight * (hp.max(0.0).min(80.0) / 80.0));
        // Without critical hits there is nothing to add to.
        let crit_damage = if crit_rate > 0.0 { 50.0 + crit_amp } else { 50.0 };
        for (total, base, sum, value) in [
            (Total::NormalAtk, 0.0, normal, normal), (Total::OmegaAtk, 0.0, omega, omega), (Total::ExAtk, 0.0, ex + per_weapon_over, ex),
            (Total::OdiousAtk, 0.0, odious, odious), (Total::Elemental, advantage, b.elemental, b.elemental), (Total::Hp, 0.0, all_hp, hp),
            (Total::DoubleAttack, 6.5, 6.5 + da, b.double_attack), (Total::TripleAttack, 3.0, 3.0 + ta, b.triple_attack),
            (Total::CriticalRate, 0.0, crit_rate, crit_rate.min(100.0)), (Total::CriticalDamage, 50.0, crit_damage, crit_damage),
            (Total::DamageCap, 0.0, all_cap, b.damage_cap), (Total::BonusDamage, 0.0, b.echo, b.echo),
            (Total::Supplemental, 0.0, b.supplemental, b.supplemental), (Total::Amplify, 0.0, amp, amp),
            (Total::DefIgnore, 0.0, all_ignore, b.def_ignore),
        ] {
            t.total(total, base, sum, value);
        }
        if b.added_hp != 0. {
            t.total(Total::AddedHp, 0., b.added_hp, b.added_hp);
        }
        for (total, v) in [
            (Total::NormalStamina, b.stamina.normal), (Total::OmegaStamina, b.stamina.omega), (Total::ExStamina, b.stamina.ex),
            (Total::NormalEnmity, b.enmity.normal), (Total::OmegaEnmity, b.enmity.omega), (Total::ExEnmity, b.enmity.ex),
        ] {
            t.total(total, 0.0, v, v);
        }
        b
    }
}

/// Picks a main weapon and nine subs from `owned` that maximise expected damage.
/// Greedy fill, then swap-improve until nothing helps.
pub fn optimize<'a>(owned: &'a [GridWeapon], ctx: &Context) -> (Vec<&'a GridWeapon>, Breakdown) {
    const SLOTS: usize = 10;
    let mains: Vec<usize> = (0..owned.len())
        .filter(|&i| ctx.main_types.is_empty() || ctx.main_types.contains(&owned[i].weapon_type))
        .collect();
    let score = |idx: &[usize]| {
        let g: Vec<&GridWeapon> = idx.iter().map(|&i| &owned[i]).collect();
        evaluate(&g, ctx).score
    };

    let mut best: Option<(Vec<usize>, f64)> = None;
    // Try the strongest few main-weapon candidates on their own, then build around each.
    let mut main_order = mains.clone();
    main_order.sort_by(|&a, &b| score(&[b]).partial_cmp(&score(&[a])).unwrap());
    for &main in main_order.iter().take(6) {
        let mut grid = vec![main];
        while grid.len() < SLOTS.min(owned.len()) {
            let next = (0..owned.len())
                .filter(|i| !grid.contains(i))
                .max_by(|&a, &b| {
                    let mut ga = grid.clone();
                    ga.push(a);
                    let mut gb = grid.clone();
                    gb.push(b);
                    score(&ga).partial_cmp(&score(&gb)).unwrap()
                });
            match next {
                Some(n) => grid.push(n),
                None => break,
            }
        }
        // Swap pass: replace any sub with any unused weapon while it improves the score.
        let mut current = score(&grid);
        loop {
            let mut improved = false;
            for slot in 1..grid.len() {
                for cand in 0..owned.len() {
                    if grid.contains(&cand) {
                        continue;
                    }
                    let old = grid[slot];
                    grid[slot] = cand;
                    let s = score(&grid);
                    if s > current + 1e-6 {
                        current = s;
                        improved = true;
                    } else {
                        grid[slot] = old;
                    }
                }
            }
            if !improved {
                break;
            }
        }
        if best.as_ref().map_or(true, |(_, s)| current > *s) {
            best = Some((grid, current));
        }
    }
    let idx = best.map(|(g, _)| g).unwrap_or_default();
    let grid: Vec<&GridWeapon> = idx.iter().map(|&i| &owned[i]).collect();
    let breakdown = evaluate(&grid, ctx);
    (grid, breakdown)
}

/// Like [`optimize`], but also picks the keys (Ultima, Opus...) of every keyed
/// weapon, in the context of the whole grid: build with each weapon's best key on
/// its own, then try every key on every keyed weapon in place, until nothing improves.
pub fn optimize_with_keys(owned: &[GridWeapon], ctx: &Context) -> (Vec<GridWeapon>, Breakdown) {
    let solo_best = |w: &GridWeapon| -> GridWeapon {
        let mut best = w.clone();
        let mut best_score = evaluate(&[&best], ctx).score;
        let mut choice = w.chosen.clone();
        for slot in 0..w.key_slots.len() {
            for opt in 0..w.key_slots[slot].1.len() {
                let mut c = choice.clone();
                c[slot] = opt;
                let cand = w.with_choice(c.clone());
                let sc = evaluate(&[&cand], ctx).score;
                if sc > best_score { best_score = sc; best = cand; choice = c; }
            }
        }
        best
    };
    let start: Vec<GridWeapon> = owned.iter().map(|w| if w.key_slots.is_empty() { w.clone() } else { solo_best(w) }).collect();
    let (grid, _) = optimize(&start, ctx);
    let mut grid: Vec<GridWeapon> = grid.into_iter().cloned().collect();
    let score = |g: &[GridWeapon]| evaluate(&g.iter().collect::<Vec<_>>(), ctx).score;
    let mut current = score(&grid);
    for _ in 0..3 {
        let mut improved = false;
        for i in 0..grid.len() {
            for slot in 0..grid[i].key_slots.len() {
                for opt in 0..grid[i].key_slots[slot].1.len() {
                    let mut c = grid[i].chosen.clone();
                    c[slot] = opt;
                    let old = grid[i].clone();
                    grid[i] = old.with_choice(c);
                    let sc = score(&grid);
                    if sc > current + 1e-6 { current = sc; improved = true; } else { grid[i] = old; }
                }
            }
        }
        if !improved { break; }
    }
    let b = evaluate(&grid.iter().collect::<Vec<_>>(), ctx);
    (grid, b)
}

/// Applies key choices written the wiki's way ("ma", "auto", "seraphic"...) to a keyed weapon.
pub fn apply_wiki_keys(w: &GridWeapon, codes: &[String]) -> GridWeapon {
    let ultima: [&[(&str, &str)]; 3] = [
        &[("will", "a1"), ("atk", "a1"), ("strife", "a2"), ("ma", "a2"), ("vitality", "a3"), ("hp", "a3"), ("strength", "a4"), ("stamina", "a4"), ("zeal", "a5"), ("enmity", "a5"), ("courage", "a6"), ("crit", "a6")],
        &[("alpha", "a1"), ("auto", "a1"), ("beta", "a2"), ("skill", "a2"), ("gamma", "a3"), ("ca", "a3"), ("ougi", "a3"), ("delta", "a4"), ("cb", "a4")],
        &[("ena", "a1"), ("cap", "a1"), ("dio", "a2"), ("healing", "a2"), ("tria", "a3"), ("seraphic", "a3"), ("tessara", "a4"), ("cbgain", "a4")],
    ];
    let opus: [&[(&str, &str)]; 2] = [
        &[("alpha", "a1"), ("auto", "a1"), ("beta", "a2"), ("skill", "a2"), ("gamma", "a3"), ("ca", "a3"), ("ougi", "a3"), ("delta", "a4"), ("cb", "a4")],
        &[("strength", "a1"), ("stamina", "a1"), ("zeal", "a2"), ("enmity", "a2"), ("strife", "a3"), ("trium", "a3"), ("progression", "a4"), ("temperament", "a5"), ("celere", "a5"), ("restoration", "a6"), ("majesty", "a6"), ("glorification", "a7"), ("glory", "a7"), ("temptation", "a8"), ("freyr", "a8"), ("forbiddance", "a9"), ("apple", "a9"), ("depravity", "a10"), ("falsehood", "a11"), ("echo", "a11"), ("ruination", "a12"), ("honing", "a13"), ("fathoms", "a14")],
    ];
    let maps: Vec<&[(&str, &str)]> = match w.series.as_deref() {
        Some("ultima") => ultima.to_vec(),
        Some("dark opus") => opus.to_vec(),
        _ => return w.clone(),
    };
    let mut chosen = w.chosen.clone();
    let mut next_map = 0;
    for code in codes {
        while next_map < maps.len() {
            let m = maps[next_map];
            next_map += 1;
            if let Some((_, key)) = m.iter().find(|(c, _)| *c == code.as_str()) {
                // map i covers the i-th keyed slot from the end of the list for Opus (its first skill is fixed)
                let slot = if maps.len() == w.key_slots.len() { next_map - 1 } else { w.key_slots.len().saturating_sub(maps.len()) + next_map - 1 };
                if let Some(idx) = w.key_slots.get(slot).and_then(|(_, o)| o.iter().position(|k| k.key == *key)) {
                    chosen[slot] = idx;
                }
                break;
            }
        }
    }
    w.with_choice(chosen)
}

/// The numbers the pack read from an aura, without what limits them. To evaluate a team, use
/// `composition::aura::load`, which checks them against the text.
pub fn summon_auras(game: &Connection, summon_id: &str, kind: &str) -> Result<Vec<Bonus>> {
    aura_effects(game, "summon_aura", &format!("{summon_id}:{kind}"))
}

/// The same for the aura at one uncap, from packs that have those.
pub(crate) fn summon_auras_at(game: &Connection, summon_id: &str, kind: &str, uncap: u32) -> Result<Vec<Bonus>> {
    aura_effects(game, "summon_aura_uncap", &format!("{summon_id}:{kind}:{uncap}"))
}

fn aura_effects(game: &Connection, source_kind: &str, source: &str) -> Result<Vec<Bonus>> {
    let mut s = game.prepare("SELECT stat, modifier_group, value_json, condition FROM effects WHERE source_kind = ?1 AND source_id = ?2")?;
    let rows = s.query_map([source_kind, source], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?)))?;
    let mut out = Vec::new();
    for r in rows {
        let (stat, group, json, condition) = r?;
        let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
        out.push(Bonus { stat, group, value: v["value"].as_f64().unwrap_or(0.0), formula: None, condition, cap: None });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weapon(id: &str, group: &str, stat: &str, value: f64) -> GridWeapon {
        let bonuses = vec![Bonus { stat: stat.into(), group: group.into(), value, formula: None, condition: None, cap: None }];
        GridWeapon {
            id: id.into(), name: id.into(), weapon_type: "sabre".into(), atk: 3000.0, skill_level: 20,
            bonuses: bonuses.clone(), unread_skills: 0, series: None, fixed: bonuses, key_slots: vec![], chosen: vec![], base_unread: 0, families: vec![],
        }
    }

    #[test]
    fn aura_and_key_predicates_survive_loading_and_stacking() {
        let db = crate::Database::open_in_memory().unwrap();
        db.game().execute("INSERT INTO effects (source_kind,source_id,stat,modifier_group,value_json,condition,certainty)
            VALUES ('summon_aura','2040008000:main','atk','elemental','{\"value\":50}','element:fire','documented')", []).unwrap();
        let mut c = ctx(summon_auras(db.game(), "2040008000", "main").unwrap());
        c.foe = None;
        assert_eq!(evaluate(&[], &c).elemental, 50.0);
        c.element = Element::Water;
        assert_eq!(evaluate(&[], &c).elemental, 0.0);
        let mut key = weapon("k", "other", "damage_amp", 15.0);
        key.bonuses[0].condition = Some("advantage;unique:key".into());
        let mut weaker = key.clone();
        weaker.bonuses[0].condition = Some("unique:key".into());
        weaker.bonuses[0].value = 5.0;
        assert_eq!(evaluate(&[&key, &weaker], &c).amplify, 5.0);
        c.foe = Some(Element::Fire);
        assert_eq!(evaluate(&[&key, &weaker], &c).amplify, 15.0);
        key.bonuses[0].condition = Some("unique:key;boost_at_least:200;advantage".into());
        c.auras = vec![aura("omega", 140.0)];
        assert_eq!(evaluate(&[&key, &weaker], &c).amplify, 5.0);
        c.auras.push(aura("omega", 60.0));
        assert_eq!(evaluate(&[&key, &weaker], &c).amplify, 15.0);
        c.auras[1].condition = Some("element:fire|dark".into());
        assert_eq!(evaluate(&[&key, &weaker], &c).amplify, 5.0);
    }

    #[test]
    fn a_boost_threshold_is_met_however_the_boost_is_split() {
        for (total, met) in [(279, false), (280, true)] {
            for from_weapons in 0..=90 {
                let mut skill = weapon("skill", "other", "damage_amp", 5.0);
                skill.bonuses[0].condition = Some("boost_at_least:280".into());
                let boost = weapon("boost", "normal", "aura_boost", f64::from(from_weapons));
                let b = evaluate(&[&skill, &boost], &ctx(vec![aura("normal", f64::from(total - from_weapons))]));
                let plain = evaluate(&[&boost], &ctx(vec![aura("normal", f64::from(total - from_weapons))]));
                assert_eq!(b.amplify > plain.amplify, met, "{total} {from_weapons}");
            }
        }
    }

    /// Everything that `Open` leaves to `add_up` or adds up itself gives the same numbers.
    #[test]
    fn a_weapon_in_an_open_place_adds_up_like_the_whole_grid() {
        let mut list = vec![weapon("boost", "normal", "aura_boost", 10.0), per_weapon("volt", "sabre", 5.0)];
        for (n, (group, stat, value)) in [
            ("normal", "atk", 15.0), ("omega", "atk", 20.0), ("ex", "atk", 25.0), ("odious", "atk", 12.0), ("elemental", "atk", 9.0),
            ("normal", "hp", 14.0), ("omega", "hp", -20.0), ("normal", "double_attack_rate", 6.0), ("normal", "triple_attack_rate", 4.0),
            ("normal", "critical_rate", 7.0), ("other", "crit_damage", 10.0), ("other", "echo", 8.0), ("other", "echo", 11.0),
            ("other", "damage_cap", 13.0), ("other", "supplemental", 1000.0), ("other", "normal_amp", 3.0), ("other", "damage_amp", 5.0), ("other", "def_ignore", 5.0),
        ].into_iter().enumerate() {
            let mut w = weapon(&format!("{stat} {n}"), group, stat, value);
            // Some are limited, wait for a boost or don't stack, and some aren't sabres.
            w.bonuses[0].condition = [None, Some("boost_at_least:60"), Some("unique:key"), Some("specialty:sabre"), Some("race:human")][n % 5].map(String::from);
            if n % 3 == 0 { w.weapon_type = "axe".into(); }
            list.push(w);
        }
        let ctx = ctx(vec![aura("normal", 50.0), aura("omega", 40.0)]);
        let read: Vec<_> = list.iter().map(|w| Ready::lean(w, &ctx)).collect();
        let auras: Vec<_> = ctx.auras.iter().map(|a| ReadyAura::read(a, &ctx)).collect();
        let (fight, nothing, mut work, mut fast) = (Fight::of(&ctx), Ready::nothing(), Work::default(), 0);
        for start in 0..read.len() {
            let grid: Vec<&Ready> = (0..10).map(|n| &read[(start + n * 3) % read.len()]).collect();
            for place in [0, 4, 9] {
                let mut others = grid.clone();
                others[place] = &nothing;
                let mut open = Open::new(&others, place, &auras, &fight);
                for new in &read {
                    let mut now = grid.clone();
                    now[place] = new;
                    let whole = add_up(&now, &auras, &fight, &mut (), &mut work);
                    let Some((b, limited)) = open.with(&now, &auras, &fight) else { continue };
                    fast += 1;
                    let numbers = |b: &Breakdown| [b.base_atk, b.normal, b.omega, b.odious, b.ex, b.elemental, b.hp, b.double_attack, b.triple_attack,
                        b.damage_cap, b.echo, b.supplemental, b.def_ignore, b.raw_per_hit, b.per_turn, b.score];
                    for (n, (a, b)) in numbers(&whole).into_iter().zip(numbers(&b)).enumerate() {
                        assert!((a - b).abs() <= a.abs() * 1e-12, "{start} {place} {} {n}: {a} {b}", new.weapon.id);
                    }
                    let mut lists = [&work.limited[..], limited].map(|l| l.iter().map(|l| (l.weapon, l.effect, l.value.to_bits())).collect::<Vec<_>>());
                    lists.iter_mut().for_each(|l| l.sort());
                    assert_eq!(lists[0], lists[1]);
                }
            }
        }
        assert!(fast > 500, "{fast}");
    }

    #[test]
    fn vivification_counts_family_weapons() {
        let viv = Bonus { stat: "atk_per_type".into(), group: "ex".into(), value: 2.0, formula: None, condition: Some("family:ironflame's".into()), cap: Some(20.0) };
        let mut a = weapon("a", "ex", "atk", 0.0);
        a.bonuses = vec![viv.clone()];
        let mut fam = weapon("b", "omega", "atk", 0.0);
        fam.families = vec!["ironflame's".into()];
        let plain = weapon("c", "omega", "atk", 0.0);
        let one = evaluate(&[&a, &fam, &plain], &ctx(vec![]));
        let two = evaluate(&[&a, &fam, &fam], &ctx(vec![]));
        assert!(two.ex > one.ex, "each family weapon adds to the boost");
    }

    /// A weapon of a type with Voltage or Wrath, and nothing else.
    fn per_weapon(id: &str, kind: &str, each: f64) -> GridWeapon {
        let mut w = weapon(id, "ex", "atk_per_type", each);
        w.weapon_type = kind.into();
        w.bonuses[0].condition = Some(format!("weapon_type:{kind}"));
        w.bonuses[0].cap = Some(80.0);
        w
    }

    /// What the totals say for EX ATK: before the limit, and after it.
    #[derive(Default)]
    struct ExTotal(f64, f64);
    impl Trace for ExTotal {
        fn total(&mut self, total: Total, _: f64, sum: f64, value: f64) {
            if total == Total::ExAtk { *self = ExTotal(sum, value); }
        }
    }

    fn ex_atk(grid: &[&GridWeapon]) -> (f64, f64) {
        let mut seen = ExTotal::default();
        trace(grid, &ctx(vec![]), &mut seen);
        assert_eq!(evaluate(grid, &ctx(vec![])).ex, seen.1);
        (seen.0, seen.1)
    }

    #[test]
    fn voltage_and_wrath_add_up_to_a_shared_limit() {
        let (axe, bow) = (per_weapon("a", "axe", 8.0), per_weapon("b", "bow", 8.0));
        let wrath = per_weapon("w", "axe", 2.0);
        let mut other = weapon("x", "omega", "atk", 0.0);
        other.weapon_type = "gun".into();
        let grid = |axes: usize, bows: usize, wraths: usize| {
            let mut g = vec![&axe; axes];
            g.extend(vec![&bow; bows]);
            g.extend(vec![&wrath; wraths]);
            while g.len() < 10 { g.push(&other); }
            g
        };
        // One copy: 8% for each axe.
        assert_eq!(ex_atk(&grid(1, 0, 0)), (8.0, 8.0));
        // Two copies: each counts both axes.
        assert_eq!(ex_atk(&grid(2, 0, 0)), (32.0, 32.0));
        // Two types: 2 axes x 8% x 2 copies, and 2 bows x 8% x 2 copies.
        assert_eq!(ex_atk(&grid(2, 2, 0)), (64.0, 64.0));
        // Voltage and Wrath count each other's axes: 3 axes x (8% + 8% + 2%).
        assert_eq!(ex_atk(&grid(2, 0, 1)), (54.0, 54.0));
        // Four copies over four axes are 128%, and three axes with three bows 144%. The limit is shared.
        assert_eq!(ex_atk(&grid(4, 0, 0)), (128.0, 80.0));
        assert_eq!(ex_atk(&grid(3, 3, 0)), (144.0, 80.0));
        // Other EX ATK isn't part of that limit.
        let plain = weapon("p", "ex", "atk", 20.0);
        let mut g = grid(4, 0, 0);
        g[9] = &plain;
        assert_eq!(ex_atk(&g), (148.0, 100.0));
    }

    #[test]
    fn a_skill_for_the_main_weapon_counts_only_there() {
        let mut hand = weapon("h", "", "damage_cap", 10.0);
        hand.bonuses[0].condition = Some("main_weapon".into());
        let other = weapon("x", "omega", "atk", 0.0);
        assert_eq!(evaluate(&[&hand, &other], &ctx(vec![])).damage_cap, 10.0);
        assert_eq!(evaluate(&[&other, &hand], &ctx(vec![])).damage_cap, 0.0);
        // One for the main character only, one that needs a status of the foe, and one the text doesn't state.
        for limit in ["mc_only", "battle:against foes with Glaciate", "unclear"] {
            hand.bonuses[0].condition = Some(format!("main_weapon;{limit}"));
            assert_eq!(evaluate(&[&hand, &other], &ctx(vec![])).damage_cap, 0.0, "{limit}");
        }
    }

    /// Known discrepancy, kept for the damage cap implementation: weapon skills count
    /// up to 20%, and sub auras add on top. Today every source is added without that limit.
    /// See "Damage caps in the ranking" in docs/p5-contract.md.
    #[test]
    #[ignore = "known discrepancy until damage caps are implemented"]
    fn weapon_skills_raise_the_damage_cap_by_at_most_20_percent() {
        let (a, b) = (weapon("a", "", "damage_cap", 15.0), weapon("b", "", "damage_cap", 8.0));
        let sub = Bonus { stat: "damage_cap".into(), ..aura("", 15.0) };
        assert_eq!(evaluate(&[&a, &b], &ctx(vec![])).damage_cap, 20.0);
        assert_eq!(evaluate(&[&a, &b], &ctx(vec![sub])).damage_cap, 35.0);
    }

    fn ctx(auras: Vec<Bonus>) -> Context {
        Context { element: Element::Fire, foe: Some(Element::Wind), base_atk: 9000.0, summon_atk: 6000.0,
                  hp: 1.0, auras, main_types: vec![], enemy_def: 10.0, survival_weight: 0.0, party_specialties: vec![], party_races: vec![], threats: Default::default() }
    }

    fn aura(group: &str, value: f64) -> Bonus {
        Bonus { stat: "aura_boost".into(), group: group.into(), value, formula: None, condition: None, cap: None }
    }

    #[test]
    fn only_family_skills_are_boosted() {
        assert!(boostable_family("Inferno's Majesty II"));
        assert!(boostable_family("Ironflame's Stamina III"));
        assert!(!boostable_family("β Revelation Albus II"));
        assert!(!boostable_family("Gladius Dominion"));
        let mut b = Bonus { stat: "atk".into(), group: "normal".into(), value: 20.0, formula: None, condition: None, cap: None };
        mark_fixed(&mut b);
        assert_eq!(b.condition.as_deref(), Some("fixed"));
    }

    #[test]
    fn soft_cap_matches_the_wiki_table() {
        assert_eq!(normal_soft_cap(250_000.0), 250_000.0);
        assert_eq!(normal_soft_cap(400_000.0), 380_000.0);
        // 300k + 100k×0.8 + 100k×0.6 + 100k×0.05 = 445k, the documented soft cap
        assert!((normal_soft_cap(600_000.0) - 445_000.0).abs() < 1e-6);
    }

    #[test]
    fn summon_boost_multiplies_its_own_group_only() {
        let g = [weapon("a", "omega", "atk", 20.0), weapon("b", "normal", "atk", 20.0)];
        let refs: Vec<&GridWeapon> = g.iter().collect();
        let b = evaluate(&refs, &ctx(vec![aura("omega", 140.0)]));
        assert!((b.omega - 48.0).abs() < 1e-9); // 20% × (1 + 1.4)
        assert!((b.normal - 20.0).abs() < 1e-9);
        assert_eq!(b.elemental, 50.0); // fire against wind
    }

    #[test]
    fn buckets_multiply_so_spreading_beats_stacking() {
        let stacked = [weapon("a", "normal", "atk", 40.0), weapon("b", "normal", "atk", 40.0)];
        let spread = [weapon("a", "normal", "atk", 40.0), weapon("c", "omega", "atk", 40.0)];
        let c = ctx(vec![]);
        let s1 = evaluate(&stacked.iter().collect::<Vec<_>>(), &c).raw_per_hit;
        let s2 = evaluate(&spread.iter().collect::<Vec<_>>(), &c).raw_per_hit;
        assert!(s2 > s1);
    }

    #[test]
    fn optimizer_follows_the_summon() {
        let mut owned = Vec::new();
        for i in 0..10 {
            owned.push(weapon(&format!("omega{i}"), "omega", "atk", 20.0));
            owned.push(weapon(&format!("normal{i}"), "normal", "atk", 20.0));
        }
        let count = |grid: &[&GridWeapon], group: &str| grid.iter().filter(|w| w.bonuses[0].group == group).count();
        let (omega_grid, _) = optimize(&owned, &ctx(vec![aura("omega", 280.0)]));
        let (normal_grid, _) = optimize(&owned, &ctx(vec![aura("normal", 300.0)]));
        assert_eq!(omega_grid.len(), 10);
        assert!(count(&omega_grid, "omega") > count(&omega_grid, "normal"));
        assert!(count(&normal_grid, "normal") > count(&normal_grid, "omega"));
    }

    /// The expected numbers are worked out from the formulas of gbf.wiki's Stamina and Enmity templates.
    #[test]
    fn stamina_and_enmity_follow_their_published_curves() {
        for (coefficient, level, hp, expected) in [
            (85.0, 10, 1.0, 4.40), (85.0, 15, 1.0, 5.59), (79.1, 15, 1.0, 6.70), // Small has its own steps from level 11
            (65.0, 15, 1.0, 9.56), (65.0, 20, 1.0, 10.50), (50.4, 15, 1.0, 22.42), (53.0, 15, 1.0, 18.64),
            (56.4, 23, 1.0, 18.64), (56.4, 25, 1.0, 19.03), (56.4, 15, 0.5, 3.83), (56.4, 15, 0.24, 0.0),
            (85.0, 20, 1.0, 5.59), // not published, so the last known value stays
        ] {
            let got = stamina(coefficient, level, hp);
            assert!((got - expected).abs() < 0.006, "{coefficient} at level {level} and {hp}: {got}");
        }
        // Both examples of the Enmity template, with its 7% skill.
        for (hp, expected) in [(1.0, 0.0), (0.5, 7.0), (0.1, 17.64)] {
            assert!((7.0 * enmity(hp) - expected).abs() < 1e-9, "{hp}");
        }
    }

    /// ATK, Stamina and Enmity of each type are totals of their own, and only Normal and Omega
    /// get the boosts to weapon skills.
    #[test]
    fn stamina_and_enmity_are_totals_of_their_own() {
        #[derive(Default)]
        struct Seen(Vec<Applied>);
        impl Trace for Seen {
            fn weapon(&mut self, _: usize, _: usize, what: Applied) { self.0.push(what); }
        }
        let run = |stat: &str, group: &str, hp: f64| {
            let mut w = weapon("w", group, stat, if stat == "stamina" { 65.0 } else { 10.0 });
            w.skill_level = 15;
            if stat == "stamina" { w.bonuses[0].formula = Some("stamina".into()); }
            let mut c = ctx(vec![aura("normal", 100.0), aura("omega", 50.0)]);
            c.hp = hp;
            let mut seen = Seen::default();
            let b = trace(&[&w], &c, &mut seen);
            assert_eq!([b.normal, b.omega, b.odious, b.ex], [0.0; 4], "{stat} {group} is not ATK");
            let all = if stat == "stamina" { b.stamina } else { b.enmity };
            ([all.normal, all.omega, all.ex], b.stamina.factor() * b.enmity.factor(), seen.0.remove(0))
        };
        // 65.0 at level 15 is 9.564 at full HP. 10% Enmity at half HP is 10%.
        for (stat, hp, value, totals) in [
            ("stamina", 1.0, 9.564, [Total::NormalStamina, Total::OmegaStamina, Total::ExStamina]),
            ("enmity", 0.5, 10.0, [Total::NormalEnmity, Total::OmegaEnmity, Total::ExEnmity]),
        ] {
            for (n, (group, boost)) in [("normal", 2.0), ("omega", 1.5), ("ex", 1.0)].into_iter().enumerate() {
                let (got, factor, what) = run(stat, group, hp);
                assert!((got[n] - value * boost).abs() < 0.02, "{stat} {group}: {got:?}");
                assert!((factor - 1.0 - got[n] / 100.0).abs() < 1e-9, "{stat} {group}: only one total");
                assert_eq!(what, Applied::Added(totals[n], got[n]));
            }
            // How the Odious ones stack isn't published, and a type nobody stated is not Normal.
            assert_eq!(run(stat, "odious", hp), ([0.0; 3], 1.0, Applied::Off(Off::StackingNotPublished)));
            assert_eq!(run(stat, "other", hp), ([0.0; 3], 1.0, Applied::NoRule));
        }
        // Stated for full HP only, as for Plenum: no guess at another HP.
        let mut plenum = weapon("p", "ex", "stamina", 17.79);
        plenum.skill_level = 15;
        let mut c = ctx(vec![]);
        assert_eq!(evaluate(&[&plenum], &c).stamina.ex, 17.79);
        c.hp = 0.9;
        assert_eq!(evaluate(&[&plenum], &c).stamina.ex, 0.0);
    }

    /// Whole multipliers. The first three are results other people published for their own
    /// calculations. The rest is worked out by hand from the published formulas.
    #[test]
    fn attack_multipliers_match_published_results() {
        // (stat, group, value, copies), (Normal aura, Omega aura, HP), multiplier
        type Case<'a> = (&'a str, &'a [(&'a str, &'a str, f64, usize)], (f64, f64, f64), f64);
        let cases: [Case; 10] = [
            // Kamigame, Stamina: six Normal ATK skills of 15% under two 120% auras are 406%, and
            // with three of them exchanged for Big Stamina at level 15 it is 640%.
            ("six ATK", &[("atk", "normal", 15.0, 6)], (240.0, 0.0, 1.0), 4.06),
            ("three ATK, three Stamina", &[("atk", "normal", 15.0, 3), ("stamina", "normal", 56.4, 3)], (240.0, 0.0, 1.0), 6.40),
            // gbfcalc.com, Formula: five Omega ATK (20%) and five Omega Enmity (14.5%) at 25% HP
            // are 472%, and adding them up would wrongly give 336%.
            ("Omega ATK and Enmity", &[("atk", "omega", 20.0, 5), ("enmity", "omega", 14.5, 5)], (0.0, 0.0, 0.25), 4.72),
            // 2 x 9.564% Stamina, 100% aura: 1.38256. ATK 2 x 18% likewise: 1.72.
            ("Normal", &[("atk", "normal", 18.0, 2), ("stamina", "normal", 65.0, 2)], (100.0, 0.0, 1.0), 1.72 * 1.38256),
            // Skills of one kind and type add up: 3 x 15.003% x 2.4, not a product of three.
            ("Omega Stamina", &[("stamina", "omega", 56.4, 3)], (0.0, 140.0, 1.0), 2.0802),
            // 1.36 Normal ATK, 1.300 Normal Stamina, 1.336 Omega ATK, 1.360 Omega Stamina.
            ("both types", &[("atk", "normal", 18.0, 1), ("stamina", "normal", 56.4, 1), ("atk", "omega", 14.0, 1), ("stamina", "omega", 56.4, 1)],
                (100.0, 140.0, 1.0), 1.36 * 1.30006 * 1.336 * 1.36007),
            // Half HP: Big Stamina gives 3.830%, and 10% Enmity gives 10%. Two factors.
            ("Stamina and Enmity", &[("stamina", "normal", 56.4, 1), ("enmity", "normal", 10.0, 1)], (0.0, 0.0, 0.5), 1.0383 * 1.10),
            // No aura reaches EX.
            ("EX", &[("atk", "ex", 20.0, 1), ("enmity", "ex", 10.0, 1), ("stamina", "ex", 56.4, 1)], (100.0, 100.0, 0.5), 1.20 * 1.10 * 1.0383),
            ("no Enmity at full HP", &[("atk", "omega", 20.0, 1), ("enmity", "omega", 14.5, 5)], (0.0, 100.0, 1.0), 1.40),
            // Odious ATK is a factor of its own. How Odious Stamina stacks isn't published.
            ("Odious", &[("atk", "odious", 20.0, 1), ("stamina", "odious", 56.4, 1)], (100.0, 100.0, 1.0), 1.20),
        ];
        for (name, skills, (normal, omega, hp), expected) in cases {
            let list: Vec<GridWeapon> = skills.iter().flat_map(|&(stat, group, value, copies)| (0..copies).map(move |_| {
                let mut w = weapon("w", group, stat, value);
                w.skill_level = 15;
                if stat == "stamina" { w.bonuses[0].formula = Some("stamina".into()); }
                w
            })).collect();
            let mut c = ctx(vec![aura("normal", normal), aura("omega", omega)]);
            c.hp = hp;
            let bare: Vec<GridWeapon> = list.iter().map(|w| GridWeapon { bonuses: vec![], ..w.clone() }).collect();
            let raw = |g: &[GridWeapon]| evaluate(&g.iter().collect::<Vec<_>>(), &c).raw_per_hit;
            let got = raw(&list) / raw(&bare);
            assert!((got / expected - 1.0).abs() < 0.0008, "{name}: {got} instead of {expected}");
        }
    }

    fn with(group: &str, stat: &str, value: f64, condition: &str) -> GridWeapon {
        let mut w = weapon("w", group, stat, value);
        w.bonuses[0].condition = Some(condition.into());
        w
    }

    #[test]
    fn a_race_limit_goes_with_the_element_and_is_never_assumed() {
        let floatie = with("normal", "atk", 14.5, "element:fire;race:primal|main_character");
        let mut c = ctx(vec![aura("normal", 100.0)]);
        c.element = Element::Fire;
        // Without a party nothing reaches a total, and the whole amount is kept for those it reaches.
        let g = evaluate(&[&floatie, &floatie], &c);
        assert_eq!((g.normal, g.limited.len(), g.limited[0].value, g.limited[0].share), (0.0, 2, 29.0, 0.0));
        let races = |list: &[&str]| list.iter().map(|r| r.to_string()).collect::<Vec<_>>();
        let gain = |who: &[&str]| g.gain(g.limited.iter().filter(|b| b.reaches(&[], &races(who))), 0.0);
        assert_eq!((gain(&["primal"]), gain(&["human", "primal"]), gain(&["other", "main_character"])), (1.58, 1.58, 1.58));
        assert_eq!((gain(&["human"]), gain(&["other"]), gain(&[])), (1.0, 1.0, 1.0));
        c.element = Element::Water;
        assert!(evaluate(&[&floatie], &c).limited.is_empty());
        // Only ATK is worked out for each member. The rest must not reach everyone.
        c.element = Element::Fire;
        for (stat, value) in [("hp", 10.0), ("double_attack_rate", 10.0), ("stamina", 10.0)] {
            let w = with("normal", stat, value, "race:primal");
            assert_eq!(placed(&w.bonuses[0], 0), Some(Off::Recipients), "{stat}");
            let g = evaluate(&[&w], &c);
            assert_eq!((g.hp, g.double_attack, g.stamina.normal, g.limited.len()), (0.0, 6.5, 0.0, 0));
        }
        for condition in ["recipients:an ally in second position", "cost:Take DMG every turn"] {
            assert_eq!(evaluate(&[&with("normal", "atk", 18.0, condition)], &c).normal, 0.0);
        }
    }

    #[test]
    fn penalties_have_the_limits_of_their_source() {
        let c = ctx(vec![aura("omega", 100.0)]);
        let (cut, slow) = (weapon("c", "other", "hp", -10.0), weapon("s", "omega", "double_attack_rate", -10.0));
        let mut slow = slow;
        slow.bonuses[0].condition = Some("fixed".into());
        assert_eq!(evaluate(&[&cut, &cut, &weapon("h", "omega", "hp", 10.0)], &c).hp, 0.0);
        assert_eq!(evaluate(&[&cut; 9], &c).hp, -70.0);
        let g = evaluate(&[&slow, &slow], &c);
        assert_eq!((g.double_attack, g.expected_hits), (0.0, 3.0 * 0.03 + 0.97));
        assert_eq!(evaluate(&[&slow, &weapon("d", "other", "double_attack_rate", 20.0)], &c).double_attack, 16.5);
    }
}
