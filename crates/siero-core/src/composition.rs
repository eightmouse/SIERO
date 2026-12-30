//! Inventory-only, headless composition pilot. The only external facts are catalog
//! records, original skill text and encounter clauses. No reference-team fallback.
use crate::engine::{self, Bonus, Context, GridWeapon};
use crate::model::Element;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, String>;
/// Preserve the percent HP tie-break before comparing flat HP, which has no common base here.
pub type Priority = [i64; 12];

pub mod assumptions;
pub mod aura;
pub mod desktop;
pub mod evaluation;
mod needs;
pub mod lending;
use evaluation::NoticeCode as N;
pub mod personal;
pub mod runtime;
mod stages;
pub mod weapon_stages;
mod grids;
mod interactions;
mod progression;
pub use progression::Confirmed;
use grids::{Grids, Known, Passives, Routes, Setting};
use progression::{Adjustment, Share};
mod report;
pub mod worth;
pub use report::{Evidence, Stat};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Plan { Auto, Charge, Normal }

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Selection {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy_uid: Option<u32>,
}

impl Selection {
    fn new(id: &str, name: &str) -> Self {
        Self { id: id.into(), name: name.into(), copy_uid: None }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Selections {
    pub characters: Vec<Selection>,
    pub weapons: Vec<Selection>,
    pub summons: Vec<Selection>,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Skill {
    /// Debuffs its text gives only after an unlock nothing can confirm, see `unlocks`. Never a tool.
    #[serde(skip)]
    unproven: Vec<String>,
    grant: Option<interactions::Grant>,
    observations: Vec<interactions::Observation>,
    source: String,
    name: String,
    hits: u16,
    dispel: bool,
    debuffs: Vec<String>,
    bar: u16,
    ca_up: bool,
    instant: bool,
    ca_self: bool,
    echo: bool,
    multi: bool,
    triple: bool,
    triple_skill: bool,
    split: u16,
    personal_echo: bool,
    triple_echo: bool,
    protect: bool,
    cuts: Vec<Element>,
    heal: bool,
    starting_bar: u16,
    family_passive: u16,
    /// The only family, as older packs write it. Read into `families`.
    #[serde(skip_serializing)]
    family: String,
    /// The families of weapon skills that `family_passive` raises.
    families: Vec<String>,
    /// Characters whose passive adds to this one. Without a source for that, only the stronger counts.
    stacks_with: Vec<String>,
}

#[derive(Clone, Deserialize)]
struct Actor {
    name: String,
    element: Element,
    uncap: u32,
    skills: Vec<Skill>,
    #[serde(default)]
    delayed: usize,
}
#[derive(Clone, Deserialize)]
struct Class {
    name: String,
    weapons: Vec<String>,
    own: Vec<Skill>,
    options: BTreeMap<String, Skill>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Focus {
    SkillDamage,
    ChargeOrSkill,
    Debuff,
    NormalOrSkill,
    Dispel,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Window {
    focus: Focus,
    clause: String,
    target: Option<u16>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Encounter {
    foe: Element,
    digest: String,
    party_pressure: bool,
    hits: Option<u16>,
    debuffs: Option<usize>,
    ca_damage: Option<u64>,
    skill_reduction: Option<u16>,
    family: Option<String>,
    boost: Option<u16>,
    window: Option<Window>,
    unverified_window: Option<String>,
    #[serde(default)]
    unmodelled: Vec<String>,
    /// Reviewed as a raid without a special check. See `desktop::REVIEWED`.
    #[serde(skip)]
    no_check: bool,
    /// The debuffs the foe is confirmed immune to, as bits of `DEBUFFS`. Only for a raid that asks for
    /// debuffs, see `immunities`.
    #[serde(skip)]
    immune: u16,
}

impl Encounter {
    /// What these skills bring in this raid. A debuff the foe is immune to is no tool here.
    fn tools<'a>(&self, skills: impl Iterator<Item = &'a Skill>) -> Tools {
        let mut t = Tools::read(skills, self.foe);
        t.debuffs &= !self.immune;
        t
    }

    /// Only what the ranking reads for this raid and strategy, to compare who could stand in for whom.
    /// `Summary::new(..).route(..)` has to give the same for both, which a test holds.
    fn useful(&self, mut t: Tools, plan: Plan) -> Tools {
        let focus = self.window.as_ref().map(|w| w.focus);
        // More than the raid asks for counts as much as enough.
        let target = self.window.as_ref().and_then(|w| w.target).unwrap_or(0);
        t.dispels = if focus == Some(Focus::Dispel) { t.dispels.min(target.max(1)) } else { 0 };
        let hits = self.hits.is_some() || !matches!(focus, None | Some(Focus::Debuff | Focus::Dispel));
        t.hits = if hits { t.hits.min(self.hits.unwrap_or(0).max(target).max(1)) } else { 0 };
        // Whether there is a debuff always matters, which one only for a raid that asks for them.
        if self.debuffs.is_none() && focus != Some(Focus::Debuff) { t.debuffs = t.debuffs.min(1); }
        if plan == Plan::Normal { t = Tools { bar: 0, ca_up: false, instant: false, ca_self: false, ..t }; }
        if plan == Plan::Charge {
            t = Tools { split: 0, echo: false, multi: false, triple: false, personal_echo: false, triple_echo: false, ..t };
        }
        t
    }

    fn is_immune(&self, debuff: &str) -> bool { debuff_bit(debuff) & self.immune != 0 }

    fn coverage(&self, hits: u16, dispels: u16, debuffs: usize, normal: bool) -> [i64; 3] {
        let hit_goal = self.hits.unwrap_or(0);
        let window_depth = match &self.window {
            Some(w) => {
                // A capped proxy for relevant tools, never a success flag.
                // Alternative channels have no common unit to add together.
                let cap = w.target.unwrap_or(0);
                match w.focus {
                    Focus::SkillDamage => hits.min(cap) as i64,
                    Focus::Debuff => debuffs.min(cap as usize) as i64,
                    Focus::Dispel => dispels.min(cap) as i64,
                    Focus::NormalOrSkill => i64::from(normal),
                    _ => 0,
                }
            }
            None => 0,
        };
        let debuff_goal = self.debuffs.unwrap_or(0);
        // A charge source alone is no evidence for a damage threshold.
        let useful_routes =
            (hit_goal > 0 && hits >= hit_goal) as i64 + (debuff_goal > 0 && debuffs >= debuff_goal) as i64;
        [useful_routes, hits.min(hit_goal) as i64, (debuffs.min(debuff_goal) as i64).max(window_depth)]
    }

    fn supports(&self, element: Element) -> bool {
        if element.advantage() != Some(self.foe) {
            return false;
        }
        if self.family.is_some() || self.boost.is_some() {
            if self.family.as_deref() != engine::omega_family(element) || self.boost.unwrap_or(0) == 0 {
                return false;
            }
        }
        if self.no_check { return true; }
        // A family boost or generic pressure alone says too little about the fight.
        self.hits.is_some_and(|n| n > 0)
            || self.skill_reduction.is_some_and(|n| n > 0)
            || (self.window.is_some() && self.unverified_window.is_none() && self.family.is_some())
    }
}
#[derive(Clone, Deserialize)]
struct Facts {
    #[serde(default)]
    interactions: bool,
    version: u32,
    built_at: String,
    actors: BTreeMap<String, Actor>,
    classes: BTreeMap<String, Class>,
    raids: BTreeMap<String, Encounter>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Job {
    pub id: String,
    /// Confirmed unlocked skills in this loadout.
    pub skills: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CopyState {
    pub uid: u32,
    pub id: String,
    pub uncap: u32,
    pub skill_level: u32,
}
/// These are confirmed max-level variants at the supplied stage. Lower stages
/// without a verified table are excluded. Slot locks refer to physical copies.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Inventory {
    pub front: BTreeMap<String, u32>,
    pub reserves: BTreeMap<String, u32>,
    pub jobs: Vec<Job>,
    pub weapons: Vec<CopyState>,
    pub locked_subs: Vec<u32>,
    pub summons: BTreeMap<String, u32>,
    pub mains: Vec<String>,
    pub fixed_subs: Vec<String>,
    pub sub_options: Vec<String>,
    pub support: String,
    pub support_stage: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Search {
    Bounded,
    Exhaustive,
    SingleStart,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Build {
    // Stable identifiers for display. Never recover IDs from the review labels.
    pub selections: Selections,
    pub details: Vec<Stat>,
    pub evidence: Vec<Evidence>,
    pub raid_id: String,
    pub class_id: String,
    pub encounter_digest: String,
    pub strategy: String,
    pub class: String,
    pub skills: Vec<String>,
    pub front: Vec<String>,
    pub reserves: Vec<String>,
    pub weapons: Vec<String>,
    pub summons: Vec<String>,
    pub reasons: Vec<String>,
    pub limits: Vec<String>,
    pub evaluated: usize,
    /// Ordered decision criteria, exposed for the small-pool control.
    pub priority: Vec<i64>,
    /// How the team was evaluated. Left out by the headless review tools.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evaluation: Option<Box<evaluation::Evaluation>>,
    #[serde(skip)]
    ranked: Ranked,
}

/// How a team was ranked, for whoever puts it together again.
#[derive(Debug, Clone, PartialEq, Default)]
struct Ranked {
    /// The reserves whose passives count. Others only fill the places.
    asked: [String; 2],
    /// With the open places that took part in the search.
    weapons: Vec<u32>,
    /// What the evaluation has to mention.
    notices: Vec<evaluation::Notice>,
}

/// What kept a search from a team, for a class package. The sentence beside it says the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shortfall {
    /// Fewer than three characters with a tool that counts here.
    Characters,
    /// No main hand, weapons and summons together boost ATK.
    Equipment,
    /// The encounter needs party protection or healing.
    Protection,
    /// No team for the chosen strategy. Another one may work.
    Plan,
    /// No attack route with the tools the encounter asks for.
    Route,
    /// The search ended early, before finding a team.
    SearchLimit,
    /// The request itself doesn't fit the search.
    Request,
}

/// A search without a team.
struct Miss {
    reason: String,
    why: Shortfall,
    /// The search left options out, so this doesn't show that no team exists.
    open: bool,
}
impl From<&str> for Miss {
    fn from(reason: &str) -> Self {
        Self { reason: reason.into(), why: Shortfall::Request, open: false }
    }
}
impl From<String> for Miss {
    fn from(reason: String) -> Self {
        Self { reason, why: Shortfall::Request, open: false }
    }
}
fn open(reason: &str) -> Miss {
    Miss { reason: reason.into(), why: Shortfall::SearchLimit, open: true }
}

/// What a search left out to stay small.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Pruned {
    pub reserves: bool,
    pub equipment: bool,
    pub frontline: bool,
}

#[derive(Clone)]
struct Summon {
    name: String,
    stage: u32,
    atk: f64,
    main: Vec<Bonus>,
    sub: Vec<Bonus>,
}
#[derive(Clone)]
pub struct Catalog {
    element: Element,
    facts: Facts,
    weapons: BTreeMap<String, (u32, GridWeapon)>,
    summons: BTreeMap<String, Summon>,
    resolved: BTreeMap<u32, GridWeapon>,
    borrowed: Option<Summon>,
    configured: BTreeMap<u32, progression::Configured>,
    /// Copies that can't be the main weapon, because they have another element.
    sub_only: BTreeSet<u32>,
    /// The other ways to fill the skills nobody stated, as copies of their own. Equip limits keep them apart.
    variants: Vec<CopyState>,
    /// The copy each of them stands for.
    variant_of: BTreeMap<u32, u32>,
    /// Copies that count without one of their skills.
    partly: BTreeSet<u32>,
    /// Races by character. One without an entry has none that is known.
    races: BTreeMap<String, Vec<String>>,
    /// Weapon specialties. Empty unless a weapon asks for them.
    specialties: BTreeMap<String, Vec<String>>,
    /// Holds one player's resolved copies and nothing from the catalog.
    personal: bool,
    /// Ends a bounded search with `swap_weapons`. Personal and sample teams do. The P4 inventories
    /// are pinned to the search without it.
    swaps: bool,
    /// For a personal search, the stat subs and aura candidates that go with each main summon.
    subs: BTreeMap<String, [Vec<String>; 2]>,
    /// The same with weaker boosts to weapon skills, down to the weakest there is. More boost isn't
    /// always better: next to a penalty it decides whether a grid has double attack.
    weaker_subs: BTreeMap<String, Vec<[Vec<String>; 2]>>,
    /// The two lists above without summons of another element, if there are any.
    own_subs: Option<(BTreeMap<String, [Vec<String>; 2]>, BTreeMap<String, Vec<[Vec<String>; 2]>>)>,
    /// For a personal search, the strongest boosts to normal and Omega weapon skills that a sub
    /// summon has, and whether the listed subs reach them with every main summon.
    most_boosts: ([f64; 2], bool),
    /// The weakest ones that a full set of listed subs leaves.
    least_boosts: [f64; 2],
    /// Leaves out the searches of `without_limited`. For comparing many requests, never for an answer.
    quick: bool,
    /// Report how the chosen team was evaluated.
    explain: bool,
}

fn bonus(stat: &str, group: &str, value: f64) -> Bonus {
    Bonus {
        stat: stat.into(),
        group: group.into(),
        value,
        condition: None,
        formula: None,
        cap: None,
    }
}

/// Ordinary series with reviewed slot rules. Weapons without a series count as ordinary too.
const ORDINARY_SERIES: [&str; 6] = ["omega", "omega rebirth", "xeno", "proven", "olden primal", "regalia"];

/// One weapon per party of each. The interface has its own words for every code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipRule {
    /// With Atma.
    Ultima,
    Celestial,
    /// Doombringer.
    Destroyer,
    Bahamut,
    Hollowsky,
    OpusDraconic,
    ProvenanceDraconic,
}

/// The equip limits that a weapon falls under. A party takes one weapon of each, in any slot. Dark
/// Opus and Draconic Provenance each exclude an ordinary Draconic weapon, but not one another.
/// Source: gbf.wiki, Weapons, "Series-Based Restriction", read on 2026-12-24. Seraphic has none.
fn equip_limits(w: &GridWeapon) -> &'static [EquipRule] {
    use EquipRule::*;
    match w.series.as_deref() {
        Some("ultima") => &[Ultima],
        Some("celestial") => &[Celestial],
        Some("destroyer") => &[Destroyer],
        Some("bahamut") => &[Bahamut],
        Some("hollowsky") => &[Hollowsky],
        Some("dark opus") => &[OpusDraconic],
        Some("draconicprovenance") => &[ProvenanceDraconic],
        Some("draconic") => &[OpusDraconic, ProvenanceDraconic],
        _ => &[],
    }
}
/// The rule that keeps these two out of one party. The first, if both apply.
fn exclusion(a: &GridWeapon, b: &GridWeapon) -> Option<EquipRule> {
    equip_limits(a).iter().find(|l| equip_limits(b).contains(l)).copied()
}
/// Whether an equip limit keeps these two out of one party.
fn exclude_each_other(a: &GridWeapon, b: &GridWeapon) -> bool {
    exclusion(a, b).is_some()
}
/// The most of these weapons that one party can take.
fn most_together<'a>(weapons: impl Iterator<Item = &'a GridWeapon>) -> usize {
    let (free, mut limited): (Vec<_>, Vec<_>) = weapons.partition(|w| equip_limits(w).is_empty());
    // What falls under one limit first, because it leaves more room.
    limited.sort_by_key(|w| equip_limits(w).len());
    let mut taken: Vec<&GridWeapon> = Vec::new();
    for w in limited { if !taken.iter().any(|t| exclude_each_other(t, w)) { taken.push(w); } }
    free.len() + taken.len()
}

/// Whether an equip limit keeps this copy out of a grid with these.
fn clashes(grid: &[Piece], w: Piece) -> bool { grid.iter().any(|x| exclude_each_other(x.1, w.1)) }
/// Whether one party can take all of these.
fn legal(grid: &[Piece]) -> bool { (1..grid.len()).all(|n| !clashes(&grid[..n], grid[n])) }
/// Those that can be equipped together, the first ones first.
fn together(pieces: Vec<Piece<'_>>) -> Vec<Piece<'_>> {
    let mut kept = Vec::new();
    for w in pieces { if !clashes(&kept, w) { kept.push(w); } }
    kept
}

/// Whether it has a skill of which only the strongest in the grid counts.
fn counts_once(w: &GridWeapon) -> bool {
    w.bonuses.iter().any(|b| b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p.starts_with("unique:"))))
}

/// Why a weapon's skills can't be scored. No key defaults, specialty averaging or
/// incomplete skill variants.
fn unsupported_skills(w: &GridWeapon) -> Vec<assumptions::Unsupported> {
    use assumptions::Unsupported::*;
    let known = |b: &Bonus| b.condition.as_deref().is_none_or(|c| c.split(';').all(|p| {
        matches!(p, "fixed" | "first_turn" | "advantage" | "main_weapon" | "mc_only" | "unclear")
            || ["battle:", "race:", "users:", "recipients:", "cost:", "unique:"].iter().any(|kind| p.starts_with(kind))
            || p.starts_with("family:")
            || p.starts_with("weapon_type:")
            || p.starts_with("boost_at_least:")
            || p.starts_with("element:")
    }));
    [
        (!w.key_slots.is_empty(), SelectableSkills),
        (w.unread_skills > 0, UnreadSkills),
        (w.bonuses.is_empty(), NoReadableSkill),
        (w.atk <= 0., NoAttack),
        (!w.bonuses.iter().all(known), SkillCondition),
    ].into_iter().filter_map(|(found, reason)| found.then_some(reason)).collect()
}

impl Catalog {
    pub fn load(game: &Connection, json: &str, element: Element) -> Result<Self> {
        Self::from_facts(game, Self::read_facts(game, json)?, element)
    }

    fn read_facts(game: &Connection, json: &str) -> Result<Facts> {
        let mut facts: Facts = serde_json::from_str(json).map_err(|e| e.to_string())?;
        desktop::review(&mut facts.raids);
        for s in facts.actors.values_mut().flat_map(|a| &mut a.skills).filter(|s| !s.family.is_empty()) {
            let family = std::mem::take(&mut s.family);
            if !s.families.contains(&family) { s.families.push(family); }
        }
        let built: String = game.query_row("SELECT value FROM meta WHERE key='built_at'", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if facts.version != 2 || facts.built_at != built {
            return Err("Mechanics snapshot mismatch. Recompile the offline facts for this pack.".into());
        }
        immunities(game, &mut facts)?;
        unlocks(game, &mut facts)?;
        Ok(facts)
    }

    fn from_facts(game: &Connection, facts: Facts, element: Element) -> Result<Self> {
        let read = || -> crate::Result<_> {
            let el = serde_json::to_value(element).unwrap();
            // Only ordinary series with reviewed slot rules. Exclude class-only
            // and special-series weapons until their constraints are represented.
            let mut query = game.prepare(&format!(
                "SELECT id,max_uncap FROM weapons WHERE element=?1 AND rarity='SSR'
                AND (series IS NULL OR series IN ('{}'))", ORDINARY_SERIES.join("','"),
            ))?;
            let stages = query
                .query_map([el.as_str()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?
                .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
            let weapons = engine::load_weapons(game, element)?
                .into_iter()
                .filter_map(|w| {
                    let stage = stages.get(&w.id)?;
                    unsupported_skills(&w).is_empty().then(|| (w.id.clone(), (*stage, w)))
                })
                .collect();
            let mut summons = BTreeMap::new();
            let mut query = game.prepare(
                "SELECT id,name,max_uncap,atk_max FROM summons WHERE element=?1 AND rarity='SSR' AND atk_max>0",
            )?;
            let mut rows = query.query([el.as_str()])?;
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                // build_pack currently reads through aura5 / atk5, even for transcendence.
                let stage = row.get::<_, u32>(2)?.min(5);
                summons.insert(
                    id.clone(),
                    Summon {
                        name: row.get(1)?,
                        stage,
                        atk: row.get::<_, i64>(3)? as f64,
                        main: engine::summon_auras(game, &id, "main")?,
                        sub: engine::summon_auras(game, &id, "sub")?,
                    },
                );
            }
            Ok((weapons, summons))
        };
        let (weapons, summons) = read().map_err(|e| e.to_string())?;
        let races = races(game).map_err(|e| e.to_string())?;
        Ok(Self {
            element,
            facts,
            weapons,
            summons,
            resolved: BTreeMap::new(),
            borrowed: None,
            configured: BTreeMap::new(),
            specialties: BTreeMap::new(),
            races,
            personal: false,
            swaps: false,
            subs: BTreeMap::new(),
            weaker_subs: BTreeMap::new(),
            own_subs: None,
            most_boosts: ([0.; 2], true),
            sub_only: BTreeSet::new(),
            variants: vec![],
            variant_of: BTreeMap::new(),
            partly: BTreeSet::new(),
            least_boosts: [0.; 2],
            quick: false,
            explain: false,
        })
    }
}

/// The races of every character the pack has them for.
fn races(game: &Connection) -> crate::Result<BTreeMap<String, Vec<String>>> {
    let mut query = game.prepare("SELECT id,race FROM characters WHERE race IS NOT NULL")?;
    let rows = query.query_map([], |r| Ok((r.get(0)?, crate::party::races_of(r.get::<_, Option<String>>(1)?.as_deref()))))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The weapon specialties of every character, as the pack's weapon types.
fn specialties(game: &Connection) -> crate::Result<BTreeMap<String, Vec<String>>> {
    let mut query = game.prepare("SELECT id,lower(specialty) FROM characters WHERE specialty IS NOT NULL")?;
    let rows = query.query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?.split(',').map(|s| s.trim().to_string()).collect())))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What decides whether a boost for some members reaches one of them.
#[derive(Clone, Copy)]
struct Who<'a> {
    races: &'a [String],
    types: &'a [String],
}

impl Who<'_> {
    fn uses(&self, weapon_type: &str) -> bool { self.types.iter().any(|t| t == weapon_type) }
}

/// The debuffs that count, each once.
const DEBUFFS: [&str; 8] = ["atk down", "def down", "da down", "ta down", "debuff res. down", "blind", "foxflame", "petrified"];

/// Its bit in `Tools::debuffs`, 0 for one that doesn't count.
fn debuff_bit(name: &str) -> u16 { DEBUFFS.iter().position(|&n| n == name).map_or(0, |i| 1 << i) }

/// The `meta` row with the immunities the raid pages state. It isn't part of the facts, because a
/// version of SIERO that doesn't know it has to read the catalog too.
const IMMUNITIES: &str = "raid_immunities";

/// The `meta` row with effects that need more than the skill itself, such as a Fate Episode.
const UNLOCKS: &str = "unlock_requirements";

/// A `meta` row that adds to the facts, if there is a readable one of the same build.
fn beside<T: serde::de::DeserializeOwned>(game: &Connection, key: &str, facts: &Facts) -> Result<Option<T>> {
    #[derive(Deserialize)]
    struct Head { version: u32, built_at: String }
    let json: Option<String> = rusqlite::OptionalExtension::optional(game.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)))
        .map_err(|e| e.to_string())?;
    Ok(json.filter(|j| serde_json::from_str::<Head>(j).is_ok_and(|h| h.version == 1 && h.built_at == facts.built_at))
        .and_then(|j| serde_json::from_str(&j).ok()))
}

/// Notes the debuffs that need an unlock the Inventory can't record, so that the result can say why
/// they don't count. The facts don't list them as the skill's own.
fn unlocks(game: &Connection, facts: &mut Facts) -> Result<()> {
    #[derive(Deserialize)]
    struct Row { skills: BTreeMap<String, Vec<Requirement>> }
    #[derive(Deserialize)]
    struct Requirement { debuffs: Vec<String> }
    let Some(row) = beside::<Row>(game, UNLOCKS, facts)? else { return Ok(()) };
    for s in facts.actors.values_mut().flat_map(|a| &mut a.skills) {
        let later = row.skills.get(&s.source).into_iter().flatten().flat_map(|r| &r.debuffs);
        s.unproven = later.filter(|name| !s.debuffs.contains(name)).cloned().collect();
    }
    Ok(())
}

/// Marks what the foes of raids that ask for debuffs are confirmed immune to. A status that varies
/// or isn't stated stays a possible tool. Without a readable row of this build nothing changes.
fn immunities(game: &Connection, facts: &mut Facts) -> Result<()> {
    #[derive(Deserialize)]
    struct Stated { immune: Vec<String> }
    #[derive(Deserialize)]
    struct Row { raids: BTreeMap<String, Stated> }
    let Some(row) = beside::<Row>(game, IMMUNITIES, facts)? else { return Ok(()) };
    for (id, raid) in &mut facts.raids {
        let asks = raid.debuffs.is_some() || raid.window.as_ref().is_some_and(|w| w.focus == Focus::Debuff);
        if let Some(stated) = row.raids.get(id).filter(|_| asks) {
            raid.immune = stated.immune.iter().fold(0, |mask, name| mask | debuff_bit(name));
        }
    }
    Ok(())
}

// These are available tools, not simultaneous casts. Count a status family
// only once and take the strongest single charge source, never sum durations.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Tools {
    hits: u16,
    dispels: u16,
    debuffs: u16,
    bar: u16,
    ca_up: bool,
    instant: bool,
    ca_self: bool,
    echo: bool,
    multi: bool,
    triple: bool,
    split: u16,
    protect: bool,
    heal: bool,
    personal_echo: bool,
    triple_echo: bool,
}
impl Tools {
    fn read<'a>(skills: impl Iterator<Item = &'a Skill>, foe: Element) -> Self {
        let mut t = Self::default();
        for s in skills {
            t.hits = t.hits.saturating_add(s.hits);
            t.dispels = t.dispels.saturating_add(u16::from(s.dispel));
            for name in &s.debuffs {
                t.debuffs |= debuff_bit(name);
            }
            t.bar = t.bar.max(s.bar);
            t.ca_up |= s.ca_up;
            t.instant |= s.instant;
            t.ca_self |= s.ca_self;
            t.echo |= s.echo;
            t.multi |= s.multi;
            t.triple |= s.triple || s.triple_skill;
            t.personal_echo |= s.personal_echo;
            t.triple_echo |= s.triple_echo;
            t.split = t.split.max(s.split);
            t.protect |= s.protect || s.cuts.contains(&foe);
            t.heal |= s.heal;
        }
        t
    }
    /// Has everything the other has.
    fn covers(&self, o: &Self) -> bool {
        self.hits >= o.hits && self.dispels >= o.dispels && self.debuffs & o.debuffs == o.debuffs
            && self.bar >= o.bar && self.split >= o.split
            && [(self.ca_up, o.ca_up), (self.instant, o.instant), (self.ca_self, o.ca_self), (self.echo, o.echo),
                (self.multi, o.multi), (self.triple, o.triple), (self.protect, o.protect), (self.heal, o.heal),
                (self.personal_echo, o.personal_echo), (self.triple_echo, o.triple_echo)].iter().all(|(a, b)| *a || !b)
    }

    /// How many different things it has.
    fn breadth(&self) -> u32 {
        self.debuffs.count_ones() + [self.hits > 0, self.dispels > 0, self.bar > 0, self.split > 0, self.ca_up, self.instant,
            self.ca_self, self.echo, self.multi, self.triple, self.protect, self.heal, self.personal_echo, self.triple_echo]
            .iter().filter(|has| **has).count() as u32
    }

    // An upper bound on the first seven coordinates, before binding. Current
    // grants can add charge or triples, never hits, statuses, safety, bar or echo.
    // Allow every route with its possible assistance and all three contributors.
    fn ceiling(self, raid: &Encounter, normal_only: bool, ca: bool, interactions: bool, channel: bool) -> [i64; 7] {
        let [routes, hits, checks] = raid.coverage(self.hits, self.dispels, self.debuffs.count_ones() as usize, true);
        let assisted = self.echo || self.triple_echo
            || (!normal_only && ((ca && self.bar > 0) || raid.hits.is_some()));
        let support = if interactions { 2 * assisted as i64 + 1 } else { assisted as i64 };
        [routes, hits, checks, support, 3, channel as i64, (self.protect && self.heal) as i64]
    }

    /// What the depth of a strategy reads, the eighth coordinate: who has it for charge attacks and for normal attacks,
    /// and three effects that count once for the party.
    fn depth(self) -> [bool; 5] { [self.instant || self.ca_self, self.triple, self.ca_up, self.multi, self.triple_echo] }

    /// An upper bound on the depth that these members reach together, before binding.
    fn depth_bound(group: [[bool; 5]; 4], ca: bool, plan: Plan) -> i64 {
        let count = |n: usize| group.iter().filter(|d| d[n]).count() as i64;
        let once = |n: usize| i64::from(group.iter().any(|d| d[n]));
        let charge = if ca && plan != Plan::Normal { count(0) + once(2) } else { 0 };
        let normal = if plan != Plan::Charge { count(1) + once(3) + once(4) } else { 0 };
        charge.max(normal)
    }

    fn bound_tools(self, other: Self) -> Self {
        Self {
            hits: self.hits.saturating_add(other.hits),
            dispels: self.dispels.saturating_add(other.dispels),
            debuffs: self.debuffs | other.debuffs,
            protect: self.protect || other.protect,
            heal: self.heal || other.heal,
            bar: self.bar.max(other.bar),
            echo: self.echo || other.echo,
            triple_echo: self.triple_echo || other.triple_echo,
            ..Self::default()
        }
    }

    fn relevant(self, ca: bool) -> bool {
        self.hits > 0
            || self.debuffs > 0
            || self.echo
            || self.multi
            || self.triple
            || self.heal
            || self.protect
            || (ca && (self.bar > 0 || self.ca_up || self.ca_self || self.instant))
    }
}

#[derive(Clone)]
struct Gear<'a> {
    hand_and_subs: Vec<(&'a CopyState, &'a GridWeapon)>,
    summons: Vec<&'a str>,
    reserve: [&'a str; 2],
    reserve_names: [&'a str; 2],
    grid: engine::Breakdown,
    ca_weapon: bool,
    /// A weapon keeps the charge bar from rising.
    no_bar: bool,
    family_count: usize,
    starting_bar: u16,
    /// What passives of characters add to Normal and Omega weapon skills.
    passives: [u16; 2],
    /// The front characters whose passives count too. Empty until they are chosen.
    front: [&'a str; 3],
    sub_cap: f64,
    sub_hp: f64,
    advantage: f64,
    /// Boosts to normal and Omega weapon skills.
    sub_boosts: [f64; 2],
    /// Whether amplified damage takes part in the ranking. The P4 inventories keep their ranking.
    amplified: bool,
    /// The boost for users of one weapon type, as (type, ATK, HP).
    dominion: Option<(&'a str, f64, f64)>,
}
impl Gear<'_> {
    fn figures(&self) -> Figures { Figures::of(&self.grid, self.ca_weapon, self.no_bar, self.starting_bar, self.amplified) }

    fn priority(&self, strategy: Strategy) -> [i64; 5] { self.figures().priority(strategy) }
}

/// What the ranking reads from a setup before it looks at who is in the team.
#[derive(Clone, Copy)]
struct Figures {
    ca_weapon: bool,
    no_bar: bool,
    starting_bar: u16,
    /// Whether amplified damage takes part in the ranking.
    amplified: bool,
    double_attack: f64,
    triple_attack: f64,
    echo: f64,
    damage_cap: f64,
    raw_per_hit: f64,
    expected_hits: f64,
    amplify: f64,
    normal_amplify: f64,
    hp: f64,
    added_hp: f64,
}
impl Figures {
    fn of(g: &engine::Breakdown, ca_weapon: bool, no_bar: bool, starting_bar: u16, amplified: bool) -> Self {
        Self {
            ca_weapon, no_bar, starting_bar, amplified, double_attack: g.double_attack, triple_attack: g.triple_attack, echo: g.echo, damage_cap: g.damage_cap,
            raw_per_hit: g.raw_per_hit, expected_hits: g.expected_hits, amplify: g.amplify, normal_amplify: g.normal_amplify, hp: g.hp, added_hp: g.added_hp,
        }
    }

    /// Whether the grid counts as multiattack support.
    fn double(&self) -> bool { self.double_attack > BASE_DOUBLE_ATTACK }

    /// Adds the coordinates that depend on the equipment to those of `Summary::route`.
    fn fill(&self, strategy: Strategy, rank: &mut Priority) {
        let [channel, start, equipment, hp, added_hp] = self.priority(strategy);
        rank[5] = channel;
        rank[8] += start;
        rank[9] = equipment;
        rank[10] = hp;
        rank[11] = added_hp;
    }

    // The equipment-dependent coordinates of Summary::evaluate_for, in rank order.
    fn priority(&self, strategy: Strategy) -> [i64; 5] {
        let g = self;
        let channel = match strategy {
            Strategy::Charge => self.ca_weapon,
            Strategy::Normal => g.double() || g.triple_attack > 3.0 || g.echo > 0.,
            Strategy::Mixed => g.damage_cap > 0.,
        };
        // Compare like-for-like availability, then the equipment contribution.
        // raw_per_hit here has unit DEF and no actor ATK. It is not damage.
        // Amplified damage multiplies whatever the attack does, also beyond its cap.
        let amplify = if !self.amplified { 0. } else if strategy == Strategy::Normal { g.amplify } else { g.amplify - g.normal_amplify };
        let equipment = g.raw_per_hit
            * (1. + amplify / 100.)
            * if strategy == Strategy::Normal {
                g.expected_hits
            } else {
                1.
            };
        [
            channel as i64,
            if strategy == Strategy::Charge { self.starting_bar as i64 } else { 0 },
            (equipment * 100.).round() as i64,
            (g.hp * 100.).round() as i64,
            g.added_hp.round() as i64,
        ]
    }
}

struct Loadout<'a> {
    class: &'a Class,
    job: &'a Job,
    mc: Tools,
    gear: Vec<Gear<'a>>,
}

impl Loadout<'_> {
    // Within each group all frontlines have identical reserve legality, attack
    // routes and Auto strategy. Keep the winner for every possible strategy
    // and every mix of recipients. Strict improvement preserves original tie order.
    fn retain_competitive(&mut self, catalog: &Catalog, pool: &[Pick]) {
        let kinds = self.kinds_of_member(catalog, pool);
        let count = kinds.len();
        let teams: Vec<[usize; 3]> = (0..count).flat_map(|a| (a..count).flat_map(move |b| (b..count).map(move |c| [a, b, c]))).collect();
        let mc = catalog.mc(self.class);
        let names: BTreeSet<_> = pool.iter().map(|p| p.actor.name.as_str()).collect();
        let mut groups = BTreeMap::new();
        for (index, gear) in self.gear.iter().enumerate() {
            let conflicts = gear.reserve_names.map(|name| names.get(name).copied());
            let winners = groups.entry((conflicts, gear.ca_weapon, gear.figures().double())).or_insert_with(|| vec![None; 3 * teams.len()]);
            let (first, shares): (_, Vec<_>) = (gear.share(&mc), kinds.iter().map(|who| gear.share(who)).collect());
            let adjusts: Vec<_> = teams.iter().map(|[a, b, c]| gear.adjustment(&[first, shares[*a], shares[*b], shares[*c]])).collect();
            for (n, strategy) in [Strategy::Charge, Strategy::Normal, Strategy::Mixed].into_iter().enumerate() {
                let [channel, start, atk, hp, added_hp] = gear.priority(strategy);
                for (winner, adjust) in winners[n * teams.len()..].iter_mut().zip(&adjusts) {
                    // Most fall short by far, so they need no exact number.
                    if winner.is_some_and(|((c, s, (best, _), _), _)| (c, s) == (channel, start) && (atk as f64 * adjust.factor) < best as f64 - 1.) { continue; }
                    let score = (channel, start, adjust.apply(atk, hp), added_hp);
                    let best = winner.get_or_insert((score, index));
                    if score > best.0 { *best = (score, index); }
                }
            }
        }
        let mut keep = vec![false; self.gear.len()];
        for (_, index) in groups.into_values().flatten().flatten() { keep[index] = true; }
        let mut flags = keep.into_iter();
        self.gear.retain(|_| flags.next().unwrap());
    }

    /// One character for every mix of boosts that these setups can tell apart.
    fn kinds_of_member<'a>(&self, catalog: &'a Catalog, pool: &[Pick]) -> Vec<Who<'a>> {
        let limited: BTreeSet<_> = self.gear.iter().flat_map(|g| &g.grid.limited).map(|b| (&b.types, &b.races)).collect();
        let limited: Vec<_> = limited.into_iter().map(|(types, races)| engine::LimitedBonus { types: types.clone(), races: races.clone(), ..Default::default() }).collect();
        let stated: BTreeSet<_> = self.gear.iter().filter_map(|g| Some(g.dominion?.0)).collect();
        let mut kinds = BTreeMap::new();
        for p in pool {
            let who = catalog.who(p.id);
            let reached: Vec<_> = limited.iter().map(|b| b.reaches(who.types, who.races)).collect();
            let users: Vec<_> = stated.iter().map(|t| who.uses(t)).collect();
            kinds.entry((users, reached)).or_insert(who);
        }
        kinds.into_values().collect()
    }
}

const AT_ONCE: usize = 4;
/// Runs over the items on a few threads and keeps their order.
fn spread<T: Sync, R: Send>(items: &[T], run: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Each takes the next item, because some take far longer than others.
    let work = || std::iter::from_fn(|| {
        let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some((n, run(items.get(n)?)))
    }).collect::<Vec<_>>();
    let mut found = std::thread::scope(|scope| {
        let others: Vec<_> = (1..items.len().min(AT_ONCE)).map(|_| scope.spawn(work)).collect();
        let mut found = work();
        for other in others { found.extend(other.join().expect("a search panicked")); }
        found
    });
    found.sort_by_key(|(n, _)| *n);
    found.into_iter().map(|(_, r)| r).collect()
}

fn pairs<T: Copy>(items: &[T]) -> impl Iterator<Item = [T; 2]> + '_ {
    items
        .iter()
        .enumerate()
        .flat_map(|(i, &a)| items[i + 1..].iter().map(move |&b| [a, b]))
}
/// The attack rate above which a grid counts as multiattack support.
const BASE_DOUBLE_ATTACK: f64 = 6.5;

fn distinct<'a>(values: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    values.into_iter().all(|v| seen.insert(v))
}
/// The sentences in `limits`, each with its code. They are only ever added together.
#[derive(Default)]
struct Caveats {
    text: Vec<String>,
    notices: Vec<evaluation::Notice>,
}
impl Caveats {
    fn push(&mut self, code: N, text: impl Into<String>) { self.about(code, &[], None, text); }
    fn about(&mut self, code: N, subjects: &[(evaluation::SourceKind, usize)], value: Option<f64>, text: impl Into<String>) {
        self.text.push(text.into());
        self.notices.push(evaluation::Notice::new(code, subjects, value));
    }
}
impl Build {
    /// Adds limits that only the caller knows.
    fn add_limits(&mut self, caveats: Caveats) {
        self.limits.extend(caveats.text);
        if let Some(e) = &mut self.evaluation { e.notices.extend(caveats.notices); }
    }

    /// Leaves out totals in Details that the evaluation has no number for.
    fn match_details(&mut self) {
        let Some(e) = &self.evaluation else { return };
        for label in e.domains.iter().filter(|d| d.total.is_none()).filter_map(|d| d.label) {
            for row in self.details.iter_mut().filter(|r| r.label == label) { row.value = None; }
        }
        // These rows multiply the totals of several types, so no single one decides.
        for (stat, label) in [("stamina", "Stamina"), ("enmity", "Enmity (estimate)")] {
            let mut own = e.effects.iter().filter(|x| x.detail.as_ref().is_some_and(|d| d.kind == evaluation::DetailKind::Stat && d.value == stat)).peekable();
            if own.peek().is_some() && own.all(|x| x.counted.is_none()) {
                for row in self.details.iter_mut().filter(|r| r.label == label) { row.value = None; }
            }
        }
    }
}

/// Every compared grid needs a boost to ATK.
fn has_attack(g: &engine::Breakdown) -> bool {
    g.normal + g.omega + g.ex > 0. || g.stamina.factor() * g.enmity.factor() > 1.
}
/// Sub auras that count. Only the strongest of each does.
const SUB_AURAS: [&str; 3] = ["damage_cap", "hp", "advantage"];
/// Weapon skills that a sub aura can boost. The strongest of each counts.
const SUB_BOOSTS: [&str; 2] = ["normal", "omega"];

fn sub_boosts_of(values: [f64; 2]) -> impl Iterator<Item = Bonus> {
    SUB_BOOSTS.into_iter().zip(values).filter(|(_, v)| *v > 0.).map(|(group, v)| bonus("aura_boost", group, v))
}

fn needs_skill_boost(b: &Bonus) -> bool {
    b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p.starts_with("boost_at_least:")))
}

/// This weapon as an upper bound counts it: what it gives, and what it takes away only if every
/// grid in question has it (`certain`). A penalty that depends on the rest of the grid isn't
/// certain, and boosts could only make one larger, so it counts without them. Everything the
/// evaluator adds up only grows with more of such weapons.
fn at_best(w: &GridWeapon, certain: bool) -> Cow<'_, GridWeapon> {
    if w.bonuses.iter().all(|b| b.value >= 0.) { return Cow::Borrowed(w); }
    let mut w = w.clone();
    w.bonuses.retain(|b| b.value >= 0. || (certain && !needs_skill_boost(b)));
    for b in w.bonuses.iter_mut().filter(|b| b.value < 0.) {
        b.condition = Some(b.condition.take().map_or("fixed".into(), |c| format!("{c};fixed")));
    }
    Cow::Owned(w)
}
/// What a weapon takes away. Main hands that differ here are not interchangeable.
fn penalties(w: &GridWeapon) -> Vec<(&str, u64)> {
    w.bonuses.iter().filter(|b| b.value < 0.).map(|b| (b.stat.as_str(), b.value.to_bits())).collect()
}
/// Whether nobody's charge bar rises with this weapon, as with Deceitful Fallacy. Nothing evaluates
/// a smaller cut, which is only named.
fn stops_bar(w: &GridWeapon) -> bool {
    w.bonuses.iter().any(|b| b.condition.as_deref().is_some_and(|c| c.contains("cost:100% hit to charge bar gain")))
}

/// Whether boosts to weapon skills can decide if a grid with this weapon has double attack. That takes
/// a penalty, or a skill that needs a certain boost: others only give more of what they already give.
fn boosts_can_decide(w: &GridWeapon) -> bool {
    w.bonuses.iter().any(|b| b.stat == "double_attack_rate"
        && (b.value < 0. || needs_skill_boost(b)))
}
/// Double attack before its limits, which hide how far a grid is from having any.
struct DoubleAttack(f64);
impl engine::Trace for DoubleAttack {
    fn total(&mut self, total: engine::Total, _: f64, sum: f64, _: f64) {
        if total == engine::Total::DoubleAttack { self.0 = sum; }
    }
}

/// What a grid offers an attack route.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Route {
    /// Has a boost to ATK, which every compared grid needs.
    attack: bool,
    charge: bool,
    double: bool,
}
/// Stat subs and the sets of aura-only subs to compare with them.
type Subs<'a> = (&'a [String], Vec<Vec<&'a String>>);
/// A main summon with its sub summons.
struct Setup<'a> {
    main: &'a String,
    fixed: &'a [String],
    subs: Vec<Vec<&'a String>>,
    /// Those with weaker boosts, for grids where that matters.
    weaker: Vec<Subs<'a>>,
    /// Without boosts to weapon skills from sub summons, and with the strongest owned ones.
    least: Setting,
    most: Setting,
    /// By place in `subs`, and then in `weaker`.
    settings: Vec<Option<Setting>>,
}
type Piece<'a> = (&'a CopyState, &'a GridWeapon);

/// Whether a summon can lead: its main aura raises ATK for this element.
fn leads(s: &Summon, element: Element) -> bool {
    s.main.iter().any(|b| engine::applies_to_element(b, element) && matches!(b.stat.as_str(), "atk" | "aura_boost") && b.value > 0.)
}

impl Catalog {
    fn actor(&self, id: &str, stage: u32) -> Option<&Actor> {
        self.facts
            .actors
            .get(id)
            .filter(|a| a.uncap == stage && a.element == self.element)
    }

    /// The grid's settings in this encounter. Characters are left out: `base_atk` and DEF are neutral.
    fn context(&self, raid: &Encounter, class: &Class, summon_atk: f64, auras: Vec<Bonus>) -> Context {
        Context { summon_atk, auras, main_types: class.weapons.clone(), ..self.fight(raid) }
    }

    /// The same without summons and class.
    fn fight(&self, raid: &Encounter) -> Context {
        Context {
            element: self.element,
            foe: Some(raid.foe),
            base_atk: 0.,
            summon_atk: 0.,
            hp: 1.,
            auras: vec![],
            main_types: vec![],
            enemy_def: 1.,
            survival_weight: 0.,
            party_specialties: vec![],
            party_races: vec![],
            threats: Default::default(),
        }
    }

    /// The auras a grid gets besides those of the main and support summon.
    fn shared_auras(&self, raid: &Encounter, sub_cap: f64, sub_boosts: [f64; 2], family_count: usize, passives: [u16; 2]) -> impl Iterator<Item = Bonus> {
        let family = (family_count > 0).then(|| bonus("aura_boost", "omega", raid.boost.unwrap_or(0) as f64));
        std::iter::once(bonus("damage_cap", "other", sub_cap)).chain(family)
            .chain(sub_boosts_of(passives.map(f64::from)))
            .chain(sub_boosts_of(sub_boosts))
    }

    /// The strongest sub aura of each kind in `SUB_AURAS`.
    fn strongest_subs<'a>(&'a self, subs: impl Iterator<Item = &'a str> + Clone) -> [f64; 3] {
        SUB_AURAS.map(|stat| subs.clone().flat_map(|id| &self.summons[id].sub)
            .filter(|b| b.stat == stat).filter_map(|b| self.sub_total(b)).fold(0.0f64, f64::max))
    }

    /// The strongest boosts to weapon skills among these sub auras. Only personal recommendations
    /// use them. The confirmed P4 profiles keep the auras they were reviewed with.
    fn sub_boosts<'a>(&'a self, subs: impl Iterator<Item = &'a str> + Clone) -> [f64; 2] {
        SUB_BOOSTS.map(|group| subs.clone().filter_map(|id| self.summons.get(id)).flat_map(|s| &s.sub)
            .filter(|b| self.personal && b.stat == "aura_boost" && b.group == group && engine::applies_to_element(b, self.element))
            .map(|b| b.value).fold(0., f64::max))
    }

    /// ATK of the main summon and the four stat subs. A friend's and the aura slots don't add any.
    fn summon_atk(&self, summons: &[&str]) -> f64 {
        summons.iter().enumerate().filter(|(i, _)| matches!(i, 0 | 2..=5)).map(|(_, id)| self.summons[*id].atk).sum()
    }

    /// The value of a sub aura, if it is one that counts for this element.
    fn sub_total(&self, b: &Bonus) -> Option<f64> {
        (engine::applies_to_element(b, self.element) && SUB_AURAS.contains(&b.stat.as_str())).then_some(b.value)
    }

    /// Main and support auras can raise HP too. The evaluator only adds the grid's.
    fn adds_hp(&self, b: &Bonus) -> bool {
        b.stat == "hp" && engine::applies_to_element(b, self.element)
    }
    fn extra_hp<'b>(&self, auras: impl IntoIterator<Item = &'b Bonus>, sub_hp: f64) -> f64 {
        sub_hp + auras.into_iter().filter(|b| self.adds_hp(b)).map(|b| b.value).sum::<f64>()
    }

    /// Weapons with the family this encounter boosts.
    fn family_count(&self, raid: &Encounter, weapons: &[&GridWeapon]) -> usize {
        weapons.iter().filter(|w| raid.family.as_ref().is_some_and(|f| {
            w.families.contains(f) && Some(f.as_str()) == engine::omega_family(self.element)
        })).count()
    }

    /// The families of this element that a passive raises, Normal and Omega. The reviewed P4 teams only
    /// know Omega.
    fn raised<'s>(&self, s: &'s Skill) -> [Vec<&'s str>; 2] {
        let (normal, omega) = (engine::normal_families(self.element), engine::omega_family(self.element));
        let of = |own: &dyn Fn(&str) -> bool| s.families.iter().map(String::as_str).filter(|f| s.family_passive > 0 && own(f)).collect();
        [of(&|f| self.personal && normal.contains(&f)), of(&|f| Some(f) == omega)]
    }

    /// The passives among these characters that count for Normal and for Omega skills of the grid, by
    /// character. They add up only where that is documented. Otherwise the strongest counts.
    fn counted_passives<'a>(&'a self, ids: impl Iterator<Item = &'a str>, weapons: &[&GridWeapon]) -> [Vec<(&'a str, u16)>; 2] {
        self.counted_among(ids, |f| weapons.iter().any(|w| w.families.iter().any(|own| own == f)))
    }

    /// The same for a grid with these families.
    fn counted_among<'a>(&'a self, ids: impl Iterator<Item = &'a str>, has: impl Fn(&str) -> bool) -> [Vec<(&'a str, u16)>; 2] {
        let all: Vec<_> = ids.filter_map(|id| self.facts.actors.get_key_value(id))
            .flat_map(|(id, a)| a.skills.iter().filter(|s| s.family_passive > 0).map(move |s| (id.as_str(), s))).collect();
        if all.is_empty() { return Default::default(); }
        [0, 1].map(|kind| {
            let mut usable: Vec<_> = all.iter().filter(|(_, s)| {
                self.raised(s)[kind].iter().any(|f| has(f))
            }).collect();
            // Few characters have one. The strongest eight are more than any team holds.
            usable.sort_by_key(|(_, s)| std::cmp::Reverse(s.family_passive));
            usable.truncate(8);
            let add_up = |(a, x): &(&str, &Skill), (b, y): &(&str, &Skill)| x.stacks_with.iter().any(|id| id == b) || y.stacks_with.iter().any(|id| id == a);
            (1u32..1 << usable.len()).filter_map(|set| {
                let chosen: Vec<_> = usable.iter().enumerate().filter(|(n, _)| set & (1 << n) != 0).map(|(_, s)| **s).collect();
                let fits = chosen.iter().enumerate().all(|(n, a)| chosen[n + 1..].iter().all(|b| add_up(a, b)));
                fits.then(|| (chosen.iter().map(|(_, s)| s.family_passive).sum::<u16>(), std::cmp::Reverse(set), chosen))
            }).max_by_key(|(sum, set, _)| (*sum, *set)).map_or(vec![], |(_, _, chosen)| chosen.into_iter().map(|(id, s)| (id, s.family_passive)).collect())
        })
    }

    /// What these characters add to Normal and Omega skills of the grid.
    fn passives<'a>(&'a self, ids: impl Iterator<Item = &'a str>, weapons: &[&GridWeapon]) -> [u16; 2] {
        self.counted_passives(ids, weapons).map(|list| list.iter().map(|(_, value)| value).sum())
    }

    /// The most that passives can add to this grid, whoever is owned.
    fn most_passives(&self, weapons: &[&GridWeapon]) -> [u16; 2] {
        self.passives(self.facts.actors.keys().map(String::as_str), weapons)
    }

    /// What these weapons are worth with a main summon, as the evaluator reads them.
    fn judge(&self, inv: &Inventory, raid: &Encounter, class: &Class, weapons: &[&GridWeapon], main: &Summon, atk: f64, boost: [u16; 2], subs: [f64; 2])
        -> (Route, engine::Breakdown)
    {
        let g = engine::evaluate(weapons, &self.settings(inv, raid, class, weapons, main, atk, boost, subs));
        let charge = self.any_supports_ca(weapons);
        (Route { attack: has_attack(&g), charge, double: g.double_attack > BASE_DOUBLE_ATTACK }, g)
    }

    #[allow(clippy::too_many_arguments)]
    fn settings(&self, inv: &Inventory, raid: &Encounter, class: &Class, weapons: &[&GridWeapon], main: &Summon, atk: f64, boost: [u16; 2], subs: [f64; 2]) -> Context {
        let mut auras = main.main.clone();
        auras.extend(self.borrowed.as_ref().or_else(|| self.summons.get(&inv.support)).into_iter().flat_map(|s| s.main.clone()));
        if self.family_count(raid, weapons) > 0 {
            auras.push(bonus("aura_boost", "omega", raid.boost.unwrap_or(0) as f64));
        }
        auras.extend(sub_boosts_of(boost.map(f64::from)));
        auras.extend(sub_boosts_of(subs));
        self.context(raid, class, main.atk + atk, auras)
    }

    /// What these weapons offer an attack route with each main summon, the main weapon first: without a
    /// reserve passive or a boost from a sub summon, and with the strongest of each that is owned.
    fn routes(&self, inv: &Inventory, raid: &Encounter, class: &Class, weapons: &[&GridWeapon]) -> Vec<Route> {
        let boost = self.most_passives(weapons);
        let subs = self.most_boosts.0;
        inv.mains.iter().filter_map(|id| self.summons.get(id)).flat_map(|main| {
            [Some(([0; 2], [0.; 2])), (boost != [0; 2] || subs != [0.; 2]).then_some((boost, subs))].into_iter().flatten()
                .map(move |(boost, subs)| self.judge(inv, raid, class, weapons, main, 0., boost, subs).0)
        }).collect()
    }

    /// Whether boosts to weapon skills decide if this grid has double attack.
    fn boosts_decide(&self, inv: &Inventory, raid: &Encounter, class: &Class, weapons: &[&GridWeapon], main: &Summon) -> bool {
        if !weapons.iter().any(|w| boosts_can_decide(w)) { return false; }
        let boost = self.most_passives(weapons);
        let double = |boost, subs| self.judge(inv, raid, class, weapons, main, 0., boost, subs).0.double;
        double([0; 2], [0.; 2]) != double(boost, self.most_boosts.0)
    }

    /// The main summons worth comparing in this grid: the strongest for each thing they make
    /// possible, then the next strongest. Two at most. The flag says whether something possible
    /// was left out, or depends on a reserve passive that isn't compared.
    fn mains<'s, 'a>(&self, inv: &Inventory, grids: &mut Grids<'a, '_>, grid: &[&Known<'a>], most: &mut Passives<'a>, setups: &'s mut [Setup<'a>])
        -> (Vec<&'s mut Setup<'a>>, bool)
    {
        let passive = |id: &String| self.facts.actors.get(id).is_some_and(|a| a.skills.iter()
            .any(|s| self.raised(s).iter().any(|f| !f.is_empty())));
        let boost = grids.added(most, grid);
        let subs = self.most_boosts.0;
        let charge = Grids::charge(grid);
        let threshold_amplification = grid.iter().any(|k| k.threshold_amplification);
        let mut options: Vec<_> = setups.iter_mut().filter_map(|setup| {
            let route = |g: &engine::Breakdown| Route { attack: has_attack(g), charge, double: g.double_attack > BASE_DOUBLE_ATTACK };
            let g = grids.read(grid, &mut setup.least, [0; 2]);
            let own = route(&g);
            let most = if boost != [0; 2] || subs != [0.; 2] { route(&grids.read(grid, &mut setup.most, boost)) } else { own };
            let mut attack = g.raw_per_hit * g.expected_hits;
            // The ordinary ATK proxy can hide a main aura that switches an equipped
            // weapon's amplification on. Compare the team-wide part this setup earns.
            if threshold_amplification {
                attack *= 1. + (g.amplify - g.normal_amplify) / 100.;
            }
            most.attack.then_some(((own, most), attack, setup))
        }).collect();
        options.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.2.main.cmp(b.2.main)));
        let mut seen = BTreeSet::new();
        let (mut keep, rest): (Vec<_>, Vec<_>) = options.into_iter().partition(|o| seen.insert(o.0));
        let hidden = keep.len() > 2 || (keep.iter().any(|((route, most), ..)| route != most)
            && (self.facts.actors.keys().any(|id| passive(id) && !inv.reserves.contains_key(id))
                || !self.most_boosts.1));
        keep.extend(rest);
        keep.truncate(2);
        (keep.into_iter().map(|o| o.2).collect(), hidden)
    }

    /// Complete grids that offer a charge attack skill, double attack, both, or neither. ATK
    /// alone can crowd these out. Weapons are tried from the most ATK down.
    fn route_grids<'a>(&self, inv: &Inventory, raid: &Encounter, class: &Class, hand: Piece<'a>, fixed: &[Piece<'a>],
                       unlocked: &[Piece<'a>]) -> Vec<Vec<Piece<'a>>> {
        let mut start = vec![hand];
        start.extend(fixed);
        if start.len() >= 10 { return vec![start]; }
        let mut spare: Vec<_> = unlocked.iter().copied().filter(|x| x.0.uid != hand.0.uid).collect();
        spare.retain(|&w| !clashes(&start, w));
        spare.sort_by_key(|(_, w)| std::cmp::Reverse((w.bonuses.iter().any(|b| b.stat == "atk"), w.atk as i64)));
        // Moves one piece into the grid. What an equip limit then keeps out leaves the rest.
        let take = |grid: &mut Vec<Piece<'a>>, free: &mut Vec<Piece<'a>>, at: usize| {
            let w = free.remove(at);
            free.retain(|&x| !clashes(&[w], x));
            grid.push(w);
        };
        // Only a boost to weapon skills lets a main summon change double attack.
        let mut seen = BTreeSet::new();
        let mains: Vec<_> = inv.mains.iter().filter_map(|id| self.summons.get(id)).filter(|s| {
            seen.insert(s.main.iter().filter(|b| b.stat == "aura_boost")
                .map(|b| (&b.group, &b.condition, b.value.to_bits())).collect::<Vec<_>>())
        }).collect();
        let with = |grid: &[Piece<'a>], w: Piece<'a>| [grid, &[w]].concat();
        let charge = |grid: &[Piece]| self.any_supports_ca(&grid.iter().map(|x| x.1).collect::<Vec<_>>());
        [(true, false), (false, true), (true, true), (false, false)].into_iter().map(|(ca, da)| {
            // The most double attack a grid gets from any main summon, or the least if it is meant
            // to have none.
            let rate = |grid: &[Piece]| {
                let weapons: Vec<_> = grid.iter().map(|x| x.1).collect();
                let (boost, subs) = if da {
                    (self.most_passives(&weapons), self.most_boosts.0)
                } else { ([0; 2], self.least_boosts) };
                let found = mains.iter().map(|main| {
                    let mut found = DoubleAttack(0.);
                    engine::trace(&weapons, &self.settings(inv, raid, class, &weapons, main, 0., boost, subs), &mut found);
                    found.0
                });
                if da { found.fold(f64::MIN, f64::max) } else { found.fold(f64::MAX, f64::min) }
            };
            let double = |grid: &[Piece]| rate(grid) > BASE_DOUBLE_ATTACK;
            let (mut grid, mut free) = (start.clone(), spare.clone());
            if ca && !charge(&grid) {
                if let Some(at) = free.iter().position(|(_, w)| self.supports_ca(w, false)) { take(&mut grid, &mut free, at); }
            }
            let no_ca = !ca && !charge(&grid);
            let (seed, rest) = (grid.clone(), free.clone());
            // Moves the weapon that brings double attack closest to what this grid is meant to have.
            // Without support for charge attacks if it is meant to lack that, as long as there are others.
            let closer = |grid: &mut Vec<Piece<'a>>, free: &mut Vec<Piece<'a>>| {
                let lacks = no_ca && free.iter().any(|x| !self.supports_ca(x.1, false));
                let best = free.iter().enumerate().filter(|(_, x)| !(lacks && self.supports_ca(x.1, false)))
                    .map(|(at, &w)| (if da { rate(&with(grid, w)) } else { -rate(&with(grid, w)) }, at))
                    .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
                if let Some((_, at)) = best { take(grid, free, at); }
            };
            if da && grid.len() < 10 && !double(&grid) {
                if let Some(at) = free.iter().position(|&w| double(&with(&grid, w))) {
                    take(&mut grid, &mut free, at);
                } else {
                    // Only several weapons together do it. Drop what isn't needed, least ATK first.
                    // Weapons that take double attack away only join if nothing works without them.
                    let gains: Vec<_> = free.iter().copied().filter(|x| penalties(x.1).iter().all(|p| p.0 != "double_attack_rate")).collect();
                    if let Some(mut needed) = [together(gains), together(free.clone())].into_iter().find(|all| double(&[&grid[..], all].concat())) {
                        for at in (0..needed.len()).rev() {
                            let w = needed.remove(at);
                            if !double(&[&grid[..], &needed].concat()) { needed.insert(at, w); }
                        }
                        if grid.len() + needed.len() <= 10 {
                            free.retain(|&(c, w)| needed.iter().all(|(n, _)| n.uid != c.uid) && !clashes(&needed, (c, w)));
                            grid.extend(needed);
                        }
                    }
                }
            }
            // The rest stays with ATK, without support this grid is meant to lack and without
            // weapons that would undo what it is meant to have.
            let fill = |mut grid: Vec<Piece<'a>>, free: Vec<Piece<'a>>| {
                let now = double(&grid);
                let mut skipped = Vec::new();
                for w in free {
                    if grid.len() == 10 { break; }
                    if clashes(&grid, w) { continue; }
                    if (no_ca && self.supports_ca(w.1, false)) || (now == da && double(&with(&grid, w)) != da) { skipped.push(w) } else { grid.push(w) }
                }
                for w in skipped {
                    if grid.len() < 10 && !clashes(&grid, w) { grid.push(w); }
                }
                grid
            };
            let first = fill(grid, free);
            if double(&first) == da { return first; }
            // Penalties can ask for a weapon that brings more, or for several. Go by double attack
            // until it fits, and then for every slot.
            let (mut grid, mut free) = (seed, rest);
            while grid.len() < 10 && !free.is_empty() && double(&grid) != da { closer(&mut grid, &mut free); }
            let second = fill(grid.clone(), free.clone());
            if double(&second) == da { return second; }
            while grid.len() < 10 && !free.is_empty() { closer(&mut grid, &mut free); }
            if double(&grid) == da { grid } else { first }
        }).filter(|grid| grid.len() == 10).collect()
    }

    /// Characters to try in the front line. `anyone` adds those without a relevant tool, who can
    /// still take a place that asks for nothing. They differ only by name, and a front has at
    /// most two others to clash with, so three are enough.
    fn candidates<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, ca: bool, anyone: Option<usize>) -> Vec<Pick<'a>> {
        let dispel_check = raid.window.as_ref().is_some_and(|w| w.focus == Focus::Dispel);
        let mut names = BTreeSet::new();
        inv.front.iter().filter_map(|(id, &stage)| {
            let actor = self.actor(id, stage)?;
            let tools = raid.tools(actor.skills.iter());
            let directed = self.facts.interactions && actor.skills.iter().any(|s| s.grant.is_some());
            (tools.relevant(ca) || directed || (dispel_check && tools.dispels > 0)
                || anyone.is_some_and(|most| names.len() < most && names.insert(actor.name.as_str())))
                .then_some(Pick { id, actor, tools })
        }).collect()
    }

    fn package<'a>(&'a self, job: &Job, raid: &Encounter) -> Option<(&'a Class, Tools)> {
        let class = self.facts.classes.get(&job.id)?;
        if job.skills.len() > 3
            || !distinct(job.skills.iter().map(String::as_str))
            || !job.skills.iter().all(|s| class.options.contains_key(s))
            || class.own.is_empty()
        {
            return None;
        }
        Some((class, raid.tools(class.own.iter().chain(job.skills.iter().map(|s| &class.options[s])))))
    }

    /// Whether some three characters would work with support that a grid of this Inventory may
    /// offer, whether or not that grid was compared. `false` shows that no team exists, whatever
    /// the search left out. It covers every character, main summon and reserve passive. With nine
    /// locked weapons every grid is checked. Otherwise the main hand and the locked weapons count
    /// in full and all others at once, but only with what they give: nobody has to equip them, so
    /// what they take away can't rule a team out. No real grid exceeds that.
    fn feasible(&self, inv: &Inventory, raid: &Encounter, ca: bool, plan: Plan) -> bool {
        let mut gear = Gear {
            hand_and_subs: vec![], summons: vec![], reserve: [""; 2], reserve_names: [""; 2], grid: Default::default(),
            ca_weapon: false, no_bar: false, family_count: 0, starting_bar: 0, passives: [0; 2], front: [""; 3], sub_cap: 0., sub_hp: 0., advantage: 0., sub_boosts: [0.; 2], amplified: self.personal, dominion: None,
        };
        let pool = self.candidates(inv, raid, ca, Some(3));
        let weapons = |locked: bool| inv.weapons.iter().filter(move |c| inv.locked_subs.contains(&c.uid) == locked)
            .filter_map(|c| Some((self.sub_only.contains(&c.uid), self.resolved.get(&c.uid)?)));
        let fixed: Vec<_> = weapons(true).map(|(_, w)| w).collect();
        let spare: Vec<_> = weapons(false).map(|(_, w)| w).chain(self.variants.iter().filter_map(|v| self.resolved.get(&v.uid))).collect();
        let leads: Vec<_> = weapons(false).filter(|(sub_only, _)| !sub_only).map(|(_, w)| w).collect();
        inv.jobs.iter().filter_map(|job| self.package(job, raid)).any(|(class, mc)| {
            let mut offers = BTreeSet::new();
            let hands = leads.iter().filter(|w| class.weapons.contains(&w.weapon_type));
            if fixed.len() == 9 && self.variants.is_empty() {
                for hand in hands {
                    offers.extend(self.routes(inv, raid, class, &[&[*hand], &fixed[..]].concat())
                        .into_iter().filter(|r| r.attack).map(|r| (r.charge, r.double)));
                }
            } else {
                // If every spare weapon is needed to fill the grid, none of them is optional.
                let all = fixed.len() + spare.len() == 10;
                let certain: Vec<_> = fixed.iter().map(|w| at_best(w, true)).collect();
                let others: Vec<_> = spare.iter().map(|w| at_best(w, all)).collect();
                // Hands differ here only by what works from the main weapon slot and by what they take away.
                let mut plain = false;
                let hands: Vec<_> = hands.filter(|w| {
                    let own = w.bonuses.iter().any(|b| b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p == "main_weapon")));
                    own || !penalties(w).is_empty() || !std::mem::replace(&mut plain, true)
                }).collect();
                for most in hands.into_iter().flat_map(|hand| {
                    let rest = spare.iter().zip(&others).filter(|(w, _)| !std::ptr::eq(**w, *hand)).map(|(_, w)| w);
                    let hand = at_best(hand, true);
                    self.routes(inv, raid, class, &std::iter::once(&hand).chain(&certain).chain(rest).map(|w| &**w).collect::<Vec<_>>())
                }).filter(|r| r.attack) {
                    offers.extend([(false, false), (true, false), (false, true), (true, true)].into_iter()
                        .filter(|(c, d)| (most.charge || !c) && (most.double || !d)));
                }
            }
            offers.into_iter().any(|(charge, double)| {
                gear.ca_weapon = charge;
                gear.grid.double_attack = BASE_DOUBLE_ATTACK + f64::from(u8::from(double));
                (0..pool.len()).any(|i| (i + 1..pool.len()).any(|j| pool[j + 1..].iter().any(|&third| {
                    let front = [pool[i], pool[j], third];
                    distinct(front.iter().map(|p| p.actor.name.as_str()))
                        && Summary::new(front, mc).evaluate_for(raid, &gear, ca, plan).is_some()
                })))
            })
        })
    }

    /// The best encounter priorities these three could reach with a class's tools, if the equipment
    /// can open these attack routes and add this much charge bar. Whatever else depends on the
    /// equipment counts as reached, so this is never too low. It ranks packages before a search.
    fn promise(raid: &Encounter, front: [Pick; 3], mc: Tools, plan: Plan, open: Route, starting_bar: u16) -> Option<[i64; 9]> {
        let mut gear = Gear {
            hand_and_subs: vec![], summons: vec![], reserve: [""; 2], reserve_names: [""; 2], grid: Default::default(),
            ca_weapon: false, no_bar: false, family_count: 0, starting_bar: 0, passives: [0; 2], front: [""; 3], sub_cap: 0., sub_hp: 0., advantage: 0., sub_boosts: [0.; 2], amplified: false, dominion: None,
        };
        gear.starting_bar = starting_bar;
        let summary = Summary::new(front, mc);
        [(true, true), (true, false), (false, true), (false, false)].into_iter()
            .filter(|(charge, double)| (open.charge || !charge) && (open.double || !double)).filter_map(|(charge, double)| {
            gear.ca_weapon = charge;
            gear.grid.double_attack = BASE_DOUBLE_ATTACK + f64::from(u8::from(double));
            let (_, rank) = summary.evaluate_for(raid, &gear, plan != Plan::Normal, plan)?;
            // The sixth asks whether the equipment supports the strategy.
            Some(std::array::from_fn(|i| if i == 5 { 1 } else { rank[i] }))
        }).max()
    }

    /// Fills reserve places that no passive asked for with the characters the front needs least.
    /// Decided after the front line, so a reserve never keeps anyone out of it.
    fn fill_reserves<'a>(&'a self, inv: &'a Inventory, front: &[Pick; 3], mut reserve: [&'a str; 2]) -> [&'a str; 2] {
        let mut names: BTreeSet<_> = front.iter().map(|p| p.actor.name.as_str()).collect();
        names.extend(reserve.iter().filter_map(|id| self.facts.actors.get(*id)).map(|a| a.name.as_str()));
        let mut spare: Vec<_> = inv.front.iter().filter_map(|(id, stage)| Some((id.as_str(), self.actor(id, *stage)?))).collect();
        spare.sort_by_key(|(id, a)| (inv.reserves.contains_key(*id), a.skills.len(), *id));
        let mut spare = spare.into_iter().filter(|(_, a)| names.insert(a.name.as_str()));
        for place in reserve.iter_mut().filter(|id| id.is_empty()) {
            if let Some((id, _)) = spare.next() { *place = id; }
        }
        reserve
    }

    /// A copy with its resolved values, if the catalog has them for its state.
    fn piece<'a>(&'a self, w: &'a CopyState) -> Option<Piece<'a>> {
        if let Some(item) = self.resolved.get(&w.uid) {
            return Some((w, item));
        }
        let (stage, item) = self.weapons.get(&w.id)?;
        (*stage == w.uncap && item.skill_level == w.skill_level).then_some((w, item))
    }

    /// The registered copy behind a piece.
    fn real(&self, uid: u32) -> u32 { self.variant_of.get(&uid).copied().unwrap_or(uid) }

    /// Whether the player chose skills of this copy. Another copy of the weapon can then be worth something else.
    fn stated(&self, (copy, item): Piece) -> bool { self.configured.contains_key(&copy.uid) || !item.key_slots.is_empty() }

    /// The boost of the Atma or Ultima weapon in this grid for users of its type. No party takes two of them.
    fn dominion(&self, grid: &[Piece]) -> Option<(&str, f64, f64)> {
        grid.iter().filter_map(|(c, _)| self.configured.get(&c.uid)).find_map(|c| c.dominion())
    }

    /// The same setup with other weapons, or `None` if they don't go together or give no ATK.
    fn with_weapons<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, class: &Class, gear: &Gear<'a>, grid: Vec<Piece<'a>>) -> Option<Gear<'a>> {
        if !legal(&grid) { return None; }
        let dominion = self.dominion(&grid);
        let weapons: Vec<_> = grid.iter().map(|x| x.1).collect();
        let family_count = self.family_count(raid, &weapons);
        let passives = self.passives(gear.reserve.into_iter().chain(gear.front), &weapons);
        let mut auras = self.summons.get(gear.summons[0])?.main.clone();
        auras.extend(self.borrowed.as_ref().or_else(|| self.summons.get(&inv.support))?.main.iter().cloned());
        auras.extend(self.shared_auras(raid, gear.sub_cap, gear.sub_boosts, family_count, passives));
        let ctx = self.context(raid, class, self.summon_atk(&gear.summons), auras);
        let mut g = engine::evaluate(&weapons, &ctx);
        g.hp += self.extra_hp(&ctx.auras, gear.sub_hp);
        if !g.raw_per_hit.is_finite() || !has_attack(&g) { return None; }
        let ca_weapon = self.any_supports_ca(&weapons);
        let no_bar = weapons.iter().any(|w| stops_bar(w));
        Some(Gear { hand_and_subs: grid, grid: g, ca_weapon, no_bar, family_count, passives, dominion, ..gear.clone() })
    }

    /// The chosen team with the passives of its front row. The search compares equipment before it knows
    /// the front, so it only counts those of sub allies. They work from the front too.
    #[allow(clippy::too_many_arguments)]
    fn with_front<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, job: &Loadout<'a>, front: &[Pick<'a>; 3], summary: &Summary,
        found: (Priority, Strategy, Gear<'a>), ca: bool, plan: Plan) -> (Priority, Strategy, Gear<'a>)
    {
        if !self.personal { return found; }
        let gear = Gear { front: front.map(|p| p.id), ..found.2.clone() };
        let Some(gear) = self.with_weapons(inv, raid, job.class, &gear, gear.hand_and_subs.clone()) else { return found };
        match self.rank(raid, job.class, front, summary, self.paired(front, job.mc, ca), &gear, ca, plan) {
            Some((strategy, rank)) => (rank, strategy, gear),
            None => found,
        }
    }

    /// Fills the slots that the search seeded by weapon ATK again, now by what each weapon does for
    /// this team. Takes the best single swap until none ranks higher, so a setup that needs two at once
    /// can still be missed. Required weapons and the characters stay. `all` also tries other main
    /// weapons and own summons, of which the search only compared some.
    #[allow(clippy::too_many_arguments)]
    fn swap_weapons<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, job: &Loadout<'a>, front: &[Pick; 3], summary: &Summary,
        found: (Priority, Strategy, Gear<'a>), ca: bool, plan: Plan, all: bool) -> (Priority, Strategy, Gear<'a>)
    {
        let mut routes = Routes::new(summary, self.paired(front, job.mc, ca), self.facts.interactions, ca, plan);
        let team = self.team(job.class, front);
        let mut grids = Grids::new(self, raid);
        let Some(support) = self.borrowed.as_ref().or_else(|| self.summons.get(&inv.support)) else { return found };
        // Copies in the same state are worth the same.
        let mut free: BTreeMap<_, Vec<Known>> = BTreeMap::new();
        let variants = self.variants.iter().filter(|v| inv.weapons.iter().any(|w| w.uid == self.real(v.uid)));
        for piece in inv.weapons.iter().filter(|w| !inv.locked_subs.contains(&w.uid)).chain(variants).filter_map(|w| self.piece(w)) {
            let (w, item) = piece;
            let stated = self.stated(piece).then_some(w.uid);
            free.entry((&w.id, w.uncap, w.skill_level, item.atk.to_bits(), stated)).or_default().push(grids.know(piece));
        }
        let start: Vec<Known> = found.2.hand_and_subs.iter().map(|p| grids.know(*p)).collect();
        let mut grid: Vec<&Known> = start.iter().collect();
        let mut passives = grids.passives(found.2.reserve.into_iter().chain(found.2.front));
        let mut best = found;
        for _ in 0..40 {
            let from = &best.2;
            let mut setting = grids.setting(&self.summons[from.summons[0]], self.summon_atk(&from.summons), from.sub_cap, from.sub_hp, from.advantage, from.sub_boosts, from.starting_bar, support);
            let used: BTreeSet<_> = grid.iter().map(|k| k.piece.0.uid).collect();
            let spare: Vec<(&Known, u32)> = free.values().filter_map(|copies| copies.iter().find(|k| !used.contains(&k.piece.0.uid)))
                .map(|k| (k, self.real(k.piece.0.uid))).collect();
            let mut top = best.0;
            let mut swap: Option<(usize, &Known)> = None;
            for slot in 0..grid.len() {
                // The main weapon and required ones stay, but other skills can be assumed for them.
                let before = grid[slot];
                let here = self.real(before.piece.0.uid);
                let stays = slot == 0 || inv.locked_subs.contains(&here);
                let mut place = grids.open(&grid, slot);
                for &(piece, copy) in &spare {
                    if stays && copy != here {
                        let hand = all && slot == 0 && job.class.weapons.contains(&piece.piece.1.weapon_type) && !self.sub_only.contains(&piece.piece.0.uid);
                        if !hand { continue; }
                    }
                    if copy != here && inv.locked_subs.contains(&copy) { continue; }
                    grid[slot] = piece;
                    if !grids.may_beat(&grid, &mut place, &setting, &mut passives, &mut routes, &team, &top) { continue; }
                    let Some(offer) = grids.offer(&grid, &mut setting, &mut passives) else { continue };
                    let Some((_, rank)) = grids.rank(&grid, &offer, &mut routes, &team) else { continue };
                    if rank > top {
                        top = rank;
                        swap = Some((slot, piece));
                    }
                }
                grid[slot] = before;
            }
            let mut summons = None;
            // Only once the weapons have settled, which saves most of the work.
            for slot in (0..if all && swap.is_none() { from.summons.len() } else { 0 }).filter(|slot| *slot != 1) {
                for (id, s) in &self.summons {
                    let taken = from.summons.iter().enumerate().any(|(n, used)| n != 1 && used == id);
                    if taken || (slot == 0 && !leads(s, self.element)) { continue; }
                    let mut other = from.summons.clone();
                    other[slot] = id;
                    let subs = other.iter().skip(2).copied();
                    let [sub_cap, sub_hp, advantage] = self.strongest_subs(subs.clone());
                    let mut setting = grids.setting(&self.summons[other[0]], self.summon_atk(&other), sub_cap, sub_hp, advantage, self.sub_boosts(subs), from.starting_bar, support);
                    let Some(offer) = grids.offer(&grid, &mut setting, &mut passives) else { continue };
                    let Some((_, rank)) = grids.rank(&grid, &offer, &mut routes, &team) else { continue };
                    if rank > top {
                        top = rank;
                        summons = Some(other);
                    }
                }
            }
            if let Some((slot, piece)) = swap { grid[slot] = piece; } else if summons.is_none() { break; }
            let pieces = grid.iter().map(|k| k.piece).collect();
            let gear = match summons {
                Some(summons) => self.with_summons(inv, raid, job.class, from, summons, pieces),
                None => self.with_weapons(inv, raid, job.class, from, pieces),
            };
            let Some(gear) = gear else { break };
            let Some((strategy, rank)) = self.rank(raid, job.class, front, summary, routes.paired, &gear, ca, plan) else { break };
            debug_assert_eq!(rank, top);
            best = (rank, strategy, gear);
        }
        best
    }

    /// `routes` compares grids for each attack route instead of the ones with the most ATK.
    fn equipment<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, search: Search, routes: bool)
        -> std::result::Result<(Vec<Loadout<'a>>, bool), Miss>
    {
        let mut copies = BTreeMap::new();
        for w in &inv.weapons {
            if copies.insert(w.uid, w).is_some() {
                return Err("Repeated weapon UID".into());
            }
        }
        let eligible: Vec<Piece> = copies
            .values()
            .filter_map(|&w| self.piece(w))
            .collect();
        let fixed: Vec<_> = eligible
            .iter()
            .copied()
            .filter(|(w, _)| inv.locked_subs.contains(&w.uid))
            .collect();
        if fixed.len() != inv.locked_subs.len() || fixed.len() > 9 {
            return Err("Unavailable or duplicate locked weapon".into());
        }
        if eligible.len() < 10 {
            return Err("Need ten compatible, verified weapon copies".into());
        }
        let flexible_pair = self.personal || (self.borrowed.is_some() && inv.fixed_subs.len() == 4);
        let valid = |id: &str| {
            self.summons
                .get(id)
                .is_some_and(|s| inv.summons.get(id) == Some(&s.stage))
        };
        let arrange = |fixed: &'a [String], options: &'a [String]| -> std::result::Result<Vec<Vec<&'a String>>, Miss> {
            if (!flexible_pair && fixed.len() != 5) || !distinct(fixed.iter().map(String::as_str)) {
                return Err("Expected five distinct locked sub summons".into());
            }
            if !fixed.iter().all(|id| valid(id)) {
                return Err("Missing locked summon or unsupported stage".into());
            }
            // Four fixed stat slots leave two unordered aura-only positions.
            let options: Vec<_> = options.iter().filter(|id| valid(id) && !fixed.contains(id)).collect();
            Ok(if self.personal && options.len() < 2 {
                // Closed or empty aura slots are a fact about this player, not a missing input.
                vec![options]
            } else if flexible_pair {
                pairs(&options).filter(|[a,b]| a != b).map(|p| p.to_vec()).collect()
            } else {
                options.into_iter().map(|s| vec![s]).collect()
            })
        };
        let valid_main = |s: &Summon| leads(s, self.element);
        let support = self.borrowed.as_ref().or_else(|| self.summons.get(&inv.support))
            .filter(|s| s.stage == inv.support_stage && valid_main(s))
            .ok_or("Missing or unsupported friend aura")?;
        let mut setups = Vec::new();
        let mut grids = Grids::new(self, raid);
        let mut read: BTreeMap<u32, Known> = BTreeMap::new();
        let mut everyone = grids.passives(self.facts.actors.keys().map(String::as_str));
        if !self.personal { arrange(&inv.fixed_subs, &inv.sub_options)?; }
        for main in inv.mains.iter().filter(|id| valid(id) && valid_main(&self.summons[*id])) {
            let (fixed, options) = match self.subs.get(main) {
                Some([fixed, options]) => (fixed, options),
                None => (&inv.fixed_subs, &inv.sub_options),
            };
            if fixed.contains(main) { continue; }
            // Subs in aura slots add nothing but their auras. Leave out sets that another one covers.
            let distinct_sets = |fixed: &'a [String], mut subs: Vec<Vec<&'a String>>| {
                let of = |set: &[&'a String]| {
                    let ids = fixed.iter().chain(set.iter().copied()).map(String::as_str);
                    let ([cap, hp, advantage], [normal, omega]) = (self.strongest_subs(ids.clone()), self.sub_boosts(ids));
                    [cap, hp, advantage, normal, omega]
                };
                let worth: Vec<_> = subs.iter().map(|set| of(set)).collect();
                let covers = |a: usize, b: usize| worth[a].iter().zip(&worth[b]).all(|(x, y)| x >= y);
                let mut n = 0..subs.len();
                subs.retain(|_| {
                    let own = n.next().unwrap();
                    !(0..worth.len()).any(|other| other != own && covers(other, own) && (other < own || !covers(own, other)))
                });
                subs
            };
            let mut subs = arrange(fixed, options)?;
            if self.personal { subs = distinct_sets(fixed, subs); }
            let weaker = self.weaker_subs.get(main).into_iter().flatten()
                .map(|[fixed, options]| Ok((fixed.as_slice(), distinct_sets(fixed, arrange(fixed, options)?))))
                .collect::<std::result::Result<_, Miss>>()?;
            let atk = fixed.iter().map(|id| self.summons[id].atk).sum::<f64>();
            let [least, most] = [[0.; 2], self.most_boosts.0].map(|boosts| {
                let s = &self.summons[main];
                grids.setting(s, s.atk + atk, 0., 0., 0., boosts, 0, support)
            });
            setups.push(Setup { main, fixed, subs, weaker, least, most, settings: vec![] });
        }
        let reserves: Vec<_> = inv
            .reserves
            .iter()
            .filter(|(id, stage)| self.actor(id, **stage).is_some())
            .map(|(id, _)| id.as_str())
            .collect();
        let reserve_pairs: Vec<[&str; 2]> = if self.personal {
            // Only passives matter here. An empty place takes anyone the front leaves over, and
            // the last option asks for nobody, so every front line keeps a legal pair.
            pairs(&reserves).chain(reserves.iter().map(|&id| [id, ""])).chain([[""; 2]]).collect()
        } else if reserves.len() < 2 {
            return Err("Need two confirmed reserves for this format".into());
        } else {
            pairs(&reserves).collect()
        };
        // With their names, the charge bar they start with and their passives, resolved once.
        let mut reserve_pairs: Vec<_> = reserve_pairs.into_iter().map(|reserve| {
            let names = reserve.map(|id| self.facts.actors.get(id).map_or("", |a| a.name.as_str()));
            let start = reserve.iter().filter_map(|id| self.facts.actors.get(*id)).flat_map(|a| &a.skills).map(|s| s.starting_bar).max().unwrap_or(0);
            (reserve, names, start, grids.passives(reserve.into_iter()))
        }).collect();
        let mut result = Vec::new();
        let mut remaining = if self.personal && search == Search::Exhaustive { usize::MAX } else { 4096 };
        // Weaker boosts have a budget of their own, so they never use up that of the other setups.
        let mut remaining_weaker = remaining;
        let mut grid_limited = false;
        for job in &inv.jobs {
            let Some((class, mc)) = self.package(job, raid) else { continue };
            let unlocked: Vec<_> = eligible
                .iter()
                .copied()
                .filter(|(w, _)| !inv.locked_subs.contains(&w.uid))
                .collect();
            let mut hands: Vec<_> = unlocked
                .iter()
                .copied()
                .filter(|&w| class.weapons.contains(&w.1.weapon_type) && !self.sub_only.contains(&w.0.uid) && !clashes(&fixed, w))
                .collect();
            hands.sort_by(|a, b| b.1.atk.total_cmp(&a.1.atk));
            if routes {
                // The hand with the most ATK for each thing it does to the locked weapons, and per
                // type, penalty and equip limit if others can still join it.
                let mut seen = BTreeSet::new();
                hands.retain(|(_, w)| {
                    let mut weapons = vec![*w];
                    weapons.extend(fixed.iter().map(|x| x.1));
                    seen.insert((self.routes(inv, raid, class, &weapons), (fixed.len() < 9).then(|| (&w.weapon_type, penalties(w), equip_limits(w)))))
                });
                hands.truncate(12);
                grid_limited = true;
            } else if search != Search::Exhaustive {
                // Equivalent hand copies leave the same multiset of spare weapons.
                let mut seen = BTreeSet::new();
                hands.retain(|(copy, item)| seen.insert((&copy.id, copy.uncap, copy.skill_level, item.atk.to_bits(),
                    self.stated((copy, item)).then_some(copy.uid))));
                // Nine locked weapons leave one grid per hand, so nothing is gained by leaving any out.
                let most = if self.personal && fixed.len() == 9 {
                    remaining / (2 * setups.iter().map(|s| s.subs.len()).max().unwrap_or(1) * reserve_pairs.len()).max(1)
                } else { 3 };
                grid_limited |= hands.len() > most;
                hands.truncate(most);
            }
            let mut gear = Vec::new();
            for hand in hands {
                let mut free: Vec<_> = unlocked.iter().copied().filter(|x| x.0.uid != hand.0.uid).collect();
                // For the pilot enumerate the final two flexible slots together. If
                // fewer slots are locked, greedily seed the other slots first.
                let mut base = vec![hand];
                base.extend(&fixed);
                let mut alternatives = Vec::new();
                if self.borrowed.is_some() && base.len() < 8 && search == Search::Bounded {
                    // Two extra complete grids per hand. Let the actual aura pair,
                    // reserve and party decide whether either family beats the ATK seed.
                    for group in ["omega", "normal"] {
                        let mut pool = free.clone();
                        pool.sort_by_key(|(_, w)| std::cmp::Reverse((
                            w.bonuses.iter().filter(|b| b.group == group && b.stat == "atk")
                                .map(|b| (b.value * 100.).round() as i64).sum::<i64>(),
                            w.atk as i64,
                        )));
                        let mut grid = base.clone();
                        for w in pool { if grid.len() < 10 && !clashes(&grid, w) { grid.push(w); } }
                        alternatives.push(grid);
                    }
                }
                if search == Search::Exhaustive && base.len() < 8 {
                    return Err("Exact control requires seven locked subs".into());
                }
                if routes {
                    alternatives = self.route_grids(inv, raid, class, hand, &fixed, &unlocked);
                } else if search != Search::Exhaustive {
                    free.sort_by_key(|(_, w)| {
                        std::cmp::Reverse((w.bonuses.iter().any(|b| b.stat == "atk"), w.atk as i64))
                    });
                    grid_limited |= base.len() < 8 || free.len() > 8;
                    while base.len() < 8 {
                        let next = free.iter().position(|&w| !clashes(&base, w)).unwrap_or(0);
                        base.push(free.remove(next));
                    }
                    if free.len() > 8 {
                        // Retain channel-specific and defensive options as well as raw ATK.
                        let mut keep = BTreeSet::new();
                        // Reserve two alternatives for configured copies before raw ATK pruning.
                        keep.extend(free.iter().filter(|x| self.stated(**x))
                            .take(2).map(|(c, _)| c.uid));
                        for stat in [
                            "ougi_damage",
                            "triple_attack_rate",
                            "hp",
                            "aura_boost",
                            "double_attack_rate",
                            "stamina",
                        ] {
                            if let Some((w, _)) = free
                                .iter()
                                .find(|(_, item)| item.bonuses.iter().any(|b| b.stat == stat && b.value > 0. && engine::placed(b, 1).is_none()))
                            {
                                keep.insert(w.uid);
                            }
                        }
                        // Keep two usable copies without allowing a large stack of
                        // one ID to crowd all other options out of the shortlist.
                        for _ in 0..2 {
                            let mut seen = BTreeSet::new();
                            for (w, _) in &free {
                                if keep.len() < 8 && !keep.contains(&w.uid) && seen.insert(&w.id) {
                                    keep.insert(w.uid);
                                }
                            }
                        }
                        free.retain(|(w, _)| keep.contains(&w.uid));
                    }
                }
                let sets: Vec<Vec<_>> = match 10 - base.len() {
                    _ if routes => vec![],
                    0 => vec![vec![]],
                    1 => free.iter().map(|&x| vec![x]).collect(),
                    _ => pairs(&free).map(|p| p.to_vec()).collect(),
                };
                let regular = sets.into_iter().map(|extra| {
                    let mut grid = base.clone();
                    grid.extend(extra);
                    grid
                });
                let mut tried = BTreeSet::new();
                let all: Vec<_> = regular.chain(alternatives).collect();
                for piece in all.iter().flatten() { read.entry(piece.0.uid).or_insert_with(|| grids.know(*piece)); }
                for grid in all {
                    if self.borrowed.is_some() {
                        let mut key = grid.iter().map(|(c, _)| c.uid).collect::<Vec<_>>();
                        key.sort_unstable();
                        if !tried.insert(key) { continue; }
                    }
                    if !legal(&grid) { continue; }
                    let weapons: Vec<_> = grid.iter().map(|x| x.1).collect();
                    let known: Vec<_> = grid.iter().map(|x| &read[&x.0.uid]).collect();
                    let dominion = self.dominion(&grid);
                    let family_count = self.family_count(raid, &weapons);
                    let ca_weapon = Grids::charge(&known);
                    let no_bar = weapons.iter().any(|w| stops_bar(w));
                    let mains = if self.personal && search != Search::Exhaustive {
                        let (mains, hidden) = self.mains(inv, &mut grids, &known, &mut everyone, &mut setups);
                        grid_limited |= hidden;
                        mains
                    } else {
                        setups.iter_mut().collect()
                    };
                    for Setup { main, fixed, subs, weaker, settings, .. } in mains {
                        let main = *main;
                        let aura = &self.summons[main];
                        let decide = !weaker.is_empty() && self.boosts_decide(inv, raid, class, &weapons, aura);
                        let weaker = weaker.iter().flat_map(|(fixed, subs)| subs.iter().map(move |s| (*fixed, s, true)));
                        'subs: for (n, (fixed, subs, weaker)) in subs.iter().map(|s| (*fixed, s, false)).chain(weaker).enumerate() {
                            if (weaker && !decide) || subs.contains(&main) { continue; }
                            let mut ids = vec![main.as_str(), inv.support.as_str()];
                            ids.extend(fixed.iter().map(String::as_str));
                            ids.extend(subs.iter().map(|s| s.as_str()));
                            let [sub_cap, sub_hp, advantage] = self.strongest_subs(ids[2..].iter().copied());
                            let sub_boosts = self.sub_boosts(ids[2..].iter().copied());
                            if settings.len() <= n { settings.resize_with(n + 1, || None); }
                            let setting = settings[n].get_or_insert_with(|| grids.setting(aura, self.summon_atk(&ids), sub_cap, sub_hp, advantage, sub_boosts, 0, support));
                            // Reserves whose passives add the same leave the same grid.
                            let mut added: Vec<([u16; 2], engine::Breakdown)> = Vec::new();
                            for (reserve, reserve_names, start, passives) in &mut reserve_pairs {
                                if !reserve_names[0].is_empty() && reserve_names[0] == reserve_names[1] {
                                    continue;
                                }
                                let budget = if weaker { &mut remaining_weaker } else { &mut remaining };
                                match budget.checked_sub(1) {
                                    Some(left) => *budget = left,
                                    None if weaker => { grid_limited = true; break 'subs; }
                                    None => return Err(open("Equipment search limit. Narrow reserve, hand or summon choices.")),
                                }
                                let boost = grids.added(passives, &known);
                                let at = added.iter().position(|(b, _)| *b == boost).unwrap_or_else(|| {
                                    let mut g = grids.read(&known, setting, boost);
                                    g.limited = grids.limited(&known);
                                    added.push((boost, g));
                                    added.len() - 1
                                });
                                let g = &added[at].1;
                                if !g.raw_per_hit.is_finite() || !has_attack(g) {
                                    continue;
                                }
                                gear.push(Gear {
                                    hand_and_subs: grid.clone(),
                                    summons: ids.clone(),
                                    reserve: *reserve,
                                    reserve_names: *reserve_names,
                                    grid: g.clone(),
                                    ca_weapon,
                                    no_bar,
                                    family_count,
                                    starting_bar: *start,
                                    passives: boost,
                                    front: [""; 3],
                                    sub_cap,
                                    sub_hp,
                                    advantage,
                                    sub_boosts,
                                    amplified: self.personal,
                                    dominion,
                                });
                            }
                        }
                    }
                }
            }
            if search == Search::SingleStart {
                // Control: keep only the strongest standalone normal grid per job.
                gear.sort_by_key(|g| {
                    std::cmp::Reverse((
                        (g.grid.raw_per_hit * g.grid.expected_hits * 100.).round() as i64,
                        (g.grid.hp * 100.).round() as i64,
                        g.grid.added_hp.round() as i64,
                    ))
                });
                gear.truncate(1);
            }
            if !gear.is_empty() {
                result.push(Loadout { job, class, mc, gear });
            }
        }
        if result.is_empty() {
            return Err(self.no_equipment(grid_limited));
        }
        Ok((result, grid_limited))
    }

    fn no_equipment(&self, limited: bool) -> Miss {
        if self.personal {
            Miss { reason: "No main hand, weapons and summons together give a supported ATK boost.".into(), why: Shortfall::Equipment, open: limited }
        } else if limited {
            open("No legal setup found within the equipment search limit. Narrow the choices and retry.")
        } else {
            "No legal class, hand, grid and summon configuration".into()
        }
    }
}

// Three actors are exchangeable in the supported facts. No position or
// turn-order bonuses are inferred, so ordered permutations are redundant.
#[derive(Clone, Copy)]
struct Pick<'a> {
    id: &'a str,
    actor: &'a Actor,
    tools: Tools,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Strategy {
    Charge,
    Normal,
    Mixed,
}
impl Strategy {
    fn name(self) -> &'static str {
        match self { Self::Charge => "Charge Attack", Self::Normal => "Normal Attack", Self::Mixed => "Mixed" }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Summary {
    hits: u16,
    dispels: u16,
    debuffs: usize,
    protection: bool,
    heal: bool,
    bar: u16,
    echo: bool,
    multi: bool,
    triples: usize,
    charge_users: usize,
    charge_buff: bool,
    split: u16,
    instant: usize,
    front_charge: bool,
    front_payoff: bool,
    front_tools: [Tools; 3],
    personal_echo: bool,
    triple_echo: bool,
}
impl Summary {
    fn new(front: [Pick; 3], mc: Tools) -> Self {
        let all = [mc, front[0].tools, front[1].tools, front[2].tools];
        Self {
            hits: all.iter().fold(0u16, |n, t| n.saturating_add(t.hits)),
            dispels: all.iter().fold(0u16, |n, t| n.saturating_add(t.dispels)),
            debuffs: all.iter().fold(0, |mask, t| mask | t.debuffs).count_ones() as usize,
            protection: all.iter().any(|t| t.protect),
            heal: all.iter().any(|t| t.heal),
            bar: all.iter().map(|t| t.bar).max().unwrap_or_default(),
            echo: all.iter().any(|t| t.echo),
            multi: all.iter().any(|t| t.multi),
            triples: all.iter().filter(|t| t.triple).count(),
            charge_users: all.iter().filter(|t| t.instant || t.ca_self).count(),
            charge_buff: all.iter().any(|t| t.ca_up),
            split: all.iter().map(|t| t.split).max().unwrap_or_default(),
            instant: all.iter().filter(|t| t.instant).count(),
            front_charge: front
                .iter()
                .any(|p| p.tools.instant || p.tools.bar > 0 || p.tools.ca_self || p.tools.ca_up),
            front_payoff: front.iter().any(|p| p.tools.instant || p.tools.ca_self),
            front_tools: front.map(|p| p.tools),
            personal_echo: all.iter().any(|t| t.triple && t.personal_echo),
            triple_echo: all.iter().any(|t| t.triple_echo),
        }
    }

    /// All that `route` reads about the front. Two fronts with the same get the same rank with any class.
    /// The debuffs come by name, because the class can have the same ones.
    fn kind(front: [Pick; 3], raid: &Encounter) -> (Self, u16, [usize; 3]) {
        let all = Self::new(front, Tools::default());
        let contributors = [Strategy::Charge, Strategy::Normal, Strategy::Mixed].map(|s| all.contributors(raid, s));
        (Self { front_tools: Default::default(), ..all }, front.iter().fold(0, |mask, p| mask | p.tools.debuffs), contributors)
    }

    fn contributors(&self, raid: &Encounter, strategy: Strategy) -> usize {
        self.front_tools
            .iter()
            .filter(|t| {
                t.protect
                    || t.heal
                    || t.debuffs != 0
                    || (raid.hits.is_some() && t.hits > 0)
                    || raid.window.as_ref().is_some_and(|w| match w.focus {
                        Focus::Dispel => t.dispels > 0,
                        Focus::Debuff => false,
                        _ => t.hits > 0,
                    })
                    || match strategy {
                        Strategy::Charge => t.bar > 0 || t.ca_up || t.instant || t.ca_self,
                        Strategy::Normal => t.echo || t.triple_echo || t.multi || t.triple,
                        Strategy::Mixed => false,
                    }
            })
            .count()
    }

    // Presence of a relevant tool, never a count of successful actions. Keep
    // normal hits, skill hits and skill uses separate for alternative windows.
    fn window_tool(&self, focus: Focus, strategy: Strategy) -> Option<&'static str> {
        match focus {
            Focus::Dispel if self.dispels > 0 => Some("buff removal"),
            Focus::Debuff if self.debuffs > 0 => Some("debuffs"),
            Focus::ChargeOrSkill if strategy == Strategy::Charge => Some("charge attack support"),
            Focus::NormalOrSkill if strategy == Strategy::Normal => Some("normal attack support"),
            Focus::SkillDamage | Focus::ChargeOrSkill | Focus::NormalOrSkill if self.hits > 0 => {
                Some("multi-hit damage skills")
            }
            _ => None,
        }
    }

    #[cfg(test)]
    fn evaluate(&self, raid: &Encounter, gear: &Gear, ca: bool) -> Option<(Strategy, Priority)> {
        self.evaluate_for(raid, gear, ca, Plan::Auto)
    }

    fn evaluate_for(&self, raid: &Encounter, gear: &Gear, ca: bool, plan: Plan) -> Option<(Strategy, Priority)> {
        let figures = gear.figures();
        let (strategy, mut rank) = self.route(raid, &figures, ca, plan)?;
        figures.fill(strategy, &mut rank);
        Some((strategy, rank))
    }

    /// The strategy, and the rank without what `Figures::fill` adds. About the equipment this may only ask whether it
    /// supports charge attacks, stops the charge bar or has double attack, because `grids::Routes` keeps the answers.
    fn route(&self, raid: &Encounter, gear: &Figures, ca: bool, plan: Plan) -> Option<(Strategy, Priority)> {
        if raid.party_pressure && !self.protection && !self.heal {
            return None;
        }
        // A resource source and a payoff must both be present. The alternative
        // NA route needs multiple compatible tools, not three unrelated attackers.
        let charge = ca
            && !gear.no_bar
            && self.front_charge
            && (self.charge_buff || self.front_payoff)
            && (self.bar > 0 || self.instant > 0)
            && (self.charge_buff || gear.ca_weapon || self.charge_users >= 2);
        let na = (self.echo && (self.triples > 0 || self.multi || gear.double()))
            || self.triples >= 2
            || (self.multi && self.triples > 0)
            || ((self.personal_echo || self.triple_echo) && self.debuffs > 0 && gear.double());
        let mixed = raid.hits.is_some_and(|goal| self.hits >= goal) && self.debuffs > 0;
        // Prefer a concrete utility plan over a specialist label supported
        // only by a generic grid effect and a single incidental skill.
        let specialist_na = na && (self.triples >= 2 || self.multi || (self.echo && self.triples > 0));
        let prefer_normal = raid.window.as_ref().is_some_and(|w| w.focus == Focus::NormalOrSkill);
        let strategy = if plan == Plan::Charge {
            charge.then_some(Strategy::Charge)?
        } else if plan == Plan::Normal {
            na.then_some(Strategy::Normal)?
        } else if prefer_normal && specialist_na {
            Strategy::Normal
        } else if mixed && !charge && !specialist_na {
            Strategy::Mixed
        } else if charge && (!na || self.charge_buff || self.charge_users >= 2) {
            Strategy::Charge
        } else if na {
            Strategy::Normal
        } else if mixed {
            Strategy::Mixed
        } else {
            return None;
        };
        if let Some(w) = &raid.window {
            self.window_tool(w.focus, strategy)?;
        }
        let [useful_routes, hits, checks] = raid.coverage(self.hits, self.dispels, self.debuffs, strategy == Strategy::Normal && specialist_na);
        let assisted = match strategy {
            Strategy::Charge => self.bar > 0,
            Strategy::Normal => {
                (self.echo && (self.multi || self.triples > 0)) || (self.triple_echo && self.triples >= 2)
            }
            Strategy::Mixed => self.hits >= raid.hits.unwrap_or(0) && self.debuffs >= raid.debuffs.unwrap_or(0),
        };
        let contributors = self.contributors(raid, strategy);
        if raid.skill_reduction.is_some() && contributors < 2 {
            return None;
        }
        let depth = match strategy {
            Strategy::Charge => self.charge_users as i64 + self.charge_buff as i64,
            Strategy::Normal => self.triples as i64 + self.multi as i64 + (self.triple_echo && self.triples > 0) as i64,
            Strategy::Mixed => 0,
        };
        Some((
            strategy,
            [
                useful_routes,
                hits,
                checks,
                assisted as i64,
                contributors as i64,
                0,
                (self.protection && self.heal) as i64,
                depth,
                if strategy == Strategy::Normal {
                    self.split as i64
                } else if strategy == Strategy::Charge {
                    self.bar as i64
                } else {
                    0
                },
                0,
                0,
                0,
            ],
        ))
    }
}

impl Catalog {
    /// `main` says whether it is the main weapon.
    fn supports_ca(&self, w: &GridWeapon, main: bool) -> bool {
        w.bonuses.iter().any(|b| self.charge_skill(b, main))
    }

    fn any_supports_ca(&self, grid: &[&GridWeapon]) -> bool {
        grid.iter().enumerate().any(|(n, w)| self.supports_ca(w, n == 0))
    }

    /// A charge attack damage skill without conditions. Only its presence is used.
    fn charge_skill(&self, b: &Bonus, main: bool) -> bool {
        b.stat == "ougi_damage"
            && b.value > 0.
            && engine::applies_to_element(b, self.element)
            && b.condition
                .as_deref()
                .unwrap_or("")
                .split(';')
                .all(|p| p.is_empty() || p == "fixed" || p.starts_with("element:") || (main && p == "main_weapon"))
    }

    /// Whether a complementary pair exists for charge attacks and for normal attacks.
    fn paired(&self, front: &[Pick; 3], mc: Tools, ca: bool) -> [bool; 2] {
        let paired = |strategy| self.facts.interactions && interactions::pair(front, mc, strategy).is_some();
        [ca && paired(Strategy::Charge), paired(Strategy::Normal)]
    }

    /// The strategy and rank of one team, or `None` if it isn't supported.
    #[allow(clippy::too_many_arguments)]
    fn rank(&self, raid: &Encounter, class: &Class, front: &[Pick; 3], summary: &Summary, paired: [bool; 2], gear: &Gear, ca: bool, plan: Plan)
        -> Option<(Strategy, Priority)>
    {
        let (strategy, mut rank) = summary.evaluate_for(raid, gear, ca, plan)?;
        if self.facts.interactions {
            let pair = match strategy {
                Strategy::Charge => paired[0],
                Strategy::Normal => paired[1],
                Strategy::Mixed => false,
            };
            rank[3] = rank[3] * 2 + i64::from(pair);
        }
        if gear.adjusts() {
            (rank[9], rank[10]) = gear.adjust(rank[9], rank[10], &self.team(class, front).map(|who| gear.share(&who)));
        }
        Some((strategy, rank))
    }

    pub fn build(&self, inv: &Inventory, raid_id: &str, ca: bool, search: Search) -> Result<Build> {
        self.build_for(inv, raid_id, ca, search, Plan::Auto)
    }

    pub fn build_for(&self, inv: &Inventory, raid_id: &str, ca: bool, search: Search, plan: Plan) -> Result<Build> {
        self.attempt(inv, raid_id, ca, search, plan, None).map(|(build, _)| build).map_err(|miss| miss.reason)
    }

    /// The bounded search. If it finds nothing, checks whether a team could exist at all, and if
    /// so searches once more with every character and, if grids were left out, with grids for
    /// each attack route. `open` is set only if one could exist and something was left out.
    fn build_or_recover(&self, inv: &Inventory, raid_id: &str, ca: bool, plan: Plan) -> std::result::Result<(Build, Pruned), Miss> {
        // A weapon that stops the charge bar rules charge attacks out for the whole grid. The search favors ATK and
        // wouldn't see that in time, so the rest of the weapons get a search of their own.
        let stops: BTreeSet<_> = inv.weapons.iter().filter(|w| ca && !inv.locked_subs.contains(&w.uid) && self.piece(w).is_some_and(|p| stops_bar(p.1))).map(|w| w.uid).collect();
        if stops.is_empty() { return self.search_or_recover(inv, raid_id, ca, plan); }
        let mut rest = inv.clone();
        rest.weapons.retain(|w| !stops.contains(&w.uid));
        let without = self.search_or_recover(&rest, raid_id, ca, plan);
        if plan == Plan::Charge { return without; }
        match (self.search_or_recover(inv, raid_id, ca, plan), without) {
            (Ok(with), Ok(without)) => Ok(if without.0.priority > with.0.priority { without } else { with }),
            (Err(_), Ok(found)) => Ok(found),
            (found, _) => found,
        }
    }

    /// The finished team with the single swaps that the searches don't try: every owned main weapon and
    /// summon, weapons that a search had left out, and front characters for this equipment. Never a lower one.
    fn polish(&self, inv: &Inventory, raid_id: &str, ca: bool, plan: Plan, build: &mut Build) {
        self.polish_equipment(inv, raid_id, ca, plan, build, None);
        loop {
            let team = worth::Finished {
                raid: raid_id, job: Job { id: build.class_id.clone(), skills: build.skills.clone() }, ca, plan, build,
                weapons: build.selections.weapons.iter().filter_map(|w| w.copy_uid).collect(), weapon_states: BTreeMap::new(), summon_states: BTreeMap::new(),
            };
            let Some(front) = self.better_front(inv, &team) else { return };
            let before = build.priority.clone();
            self.polish_equipment(inv, raid_id, ca, plan, build, Some(front));
            if build.priority <= before { return; }
        }
    }

    /// With another front row the reserves stay.
    fn polish_equipment(&self, inv: &Inventory, raid_id: &str, ca: bool, plan: Plan, build: &mut Build, front: Option<[String; 3]>) {
        let picks = &build.selections;
        let ids = |list: &[Selection]| list.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        let used: Vec<u32> = picks.weapons.iter().filter_map(|w| w.copy_uid).collect();
        let team: BTreeSet<&str> = match &front {
            Some(front) => front.iter().map(String::as_str).chain(picks.characters.iter().skip(3).map(|c| c.id.as_str())).collect(),
            None => picks.characters.iter().map(|c| c.id.as_str()).collect(),
        };
        let subs = picks.summons.get(2..).unwrap_or_default();
        let (stat, aura) = subs.split_at(subs.len().min(4));
        // Nothing but this team, so the search can only find it again.
        let only = |all: &BTreeMap<String, u32>| all.iter().filter(|(id, _)| team.contains(id.as_str())).map(|(id, n)| (id.clone(), *n)).collect();
        let start = Inventory {
            front: only(&inv.front), reserves: only(&inv.reserves),
            jobs: vec![Job { id: build.class_id.clone(), skills: build.skills.clone() }],
            weapons: inv.weapons.iter().chain(&self.variants).filter(|w| w.id.is_empty() || used.contains(&w.uid)).cloned().collect(),
            locked_subs: used.iter().skip(1).copied().collect(), mains: vec![picks.summons[0].id.clone()], ..inv.clone()
        };
        let small = Self {
            subs: [(picks.summons[0].id.clone(), [ids(stat), ids(aura)])].into(), weaker_subs: BTreeMap::new(), own_subs: None, ..self.clone()
        };
        if let Ok((better, _)) = small.attempt_from(&start, Some(inv), raid_id, ca, Search::Bounded, plan, Some(false)) {
            if better.priority > build.priority { *build = Build { evaluated: build.evaluated + better.evaluated, ..better }; }
        }
    }

    fn search_or_recover(&self, inv: &Inventory, raid_id: &str, ca: bool, plan: Plan) -> std::result::Result<(Build, Pruned), Miss> {
        let first = match self.attempt(inv, raid_id, ca, Search::Bounded, plan, None) {
            Err(miss) => miss,
            Ok(found) => return Ok(self.without_limited(inv, raid_id, ca, plan, found)),
        };
        let raid = self.facts.raids.get(raid_id).ok_or("Unknown encounter")?;
        if !self.feasible(inv, raid, ca, plan) { return Err(Miss { open: false, ..first }); }
        let mut again = self.attempt(inv, raid_id, ca, Search::Bounded, plan, Some(first.open));
        // The first search can end before it gets to the weapons. The second is then the first to
        // look at them, and if it had to leave some out, the grids for each route are still to come.
        if !first.open && again.as_ref().is_err_and(|miss| miss.open) {
            again = self.attempt(inv, raid_id, ca, Search::Bounded, plan, Some(true));
        }
        match again {
            Err(again) => {
                if let Some(found) = self.with_other_skills(inv, raid_id, ca, plan) { return Ok(found); }
                // Only the first way to fill the open skills had a full search.
                let open = first.open || again.open || !self.variants.is_empty();
                let mut reason = again.reason;
                if open { reason.push_str(" The search was limited. Other configurations may work."); }
                Err(Miss { reason, why: again.why, open })
            }
            found => found,
        }
    }

    /// The search takes each weapon with one choice of its open skills. If that gives no team, another choice can
    /// still open an attack route: one that supports charge attacks, or one with double attack.
    fn with_other_skills(&self, inv: &Inventory, raid_id: &str, ca: bool, plan: Plan) -> Option<(Build, Pruned)> {
        let doubles = |w: &GridWeapon| w.bonuses.iter().any(|b| b.stat == "double_attack_rate" && b.value > 0.);
        let opens: [&dyn Fn(&GridWeapon) -> bool; 2] = [&|w| ca && self.supports_ca(w, true), &doubles];
        opens.into_iter().filter_map(|opens| {
            let mut other = inv.clone();
            let mut changed = false;
            for w in other.weapons.iter_mut().filter(|w| !inv.locked_subs.contains(&w.uid)) {
                if self.piece(w).is_none_or(|p| opens(p.1)) { continue; }
                let Some(v) = self.variants.iter().find(|v| self.real(v.uid) == w.uid && self.piece(v).is_some_and(|p| opens(p.1))) else { continue };
                (*w, changed) = (v.clone(), true);
            }
            changed.then(|| self.attempt(&other, raid_id, ca, Search::Bounded, plan, Some(true)).ok()).flatten()
        }).max_by(|a, b| a.0.priority.cmp(&b.0.priority))
    }

    /// A search that left grids out improves one setup only. A weapon that a party takes once can win the
    /// start and still lead to less than the rest would. So this also searches without the
    /// weapons of each limit in turn, without those the best team so far doesn't use, and without any, and keeps
    /// the best team.
    fn without_limited(&self, inv: &Inventory, raid_id: &str, ca: bool, plan: Plan, found: (Build, Pruned)) -> (Build, Pruned) {
        if !self.personal || !self.swaps || self.quick || !found.1.equipment { return found; }
        let mut best = found;
        // The same goes for the main summon: what is best with the first grid isn't always best with the
        // grid that suits it. So each kind of main aura gets a search of its own.
        let mut kinds: BTreeMap<BTreeSet<(&str, &str)>, Vec<String>> = BTreeMap::new();
        for id in &inv.mains {
            let Some(s) = self.summons.get(id) else { continue };
            let kind = s.main.iter().filter(|b| matches!(b.stat.as_str(), "atk" | "aura_boost") && b.value > 0. && engine::applies_to_element(b, self.element))
                .map(|b| (b.stat.as_str(), b.group.as_str())).collect();
            kinds.entry(kind).or_default().push(id.clone());
        }
        let mut others: Vec<(Option<&Self>, Inventory)> = if kinds.len() > 1 {
            // The kind that won already had its search.
            kinds.into_values().filter(|mains| !mains.contains(&best.0.selections.summons[0].id)).map(|mains| (None, Inventory { mains, ..inv.clone() })).collect()
        } else { vec![] };
        // More to choose from can also lead to less. So this also searches with the equipment of the
        // team's own element alone, and with what is fully read among that.
        let foreign = self.own_subs.is_some() || !self.sub_only.is_empty();
        let own = (foreign || !self.partly.is_empty()).then(|| {
            let mut own = self.clone();
            if let Some((subs, weaker)) = own.own_subs.take() { (own.subs, own.weaker_subs) = (subs, weaker); }
            own.measure_subs();
            own
        });
        if let Some(own) = &own {
            let mut rest = Inventory { mains: own.subs.keys().cloned().collect(), ..inv.clone() };
            for (applies, out) in [(foreign, &self.sub_only), (!self.partly.is_empty(), &self.partly)] {
                rest.weapons.retain(|w| !out.contains(&w.uid) || inv.locked_subs.contains(&w.uid));
                if applies { others.push((Some(own), rest.clone())); }
            }
        }
        for (other, (own, tried)) in spread(&others, |(own, inv)| own.unwrap_or(self).attempt(inv, raid_id, ca, Search::Bounded, plan, None)).into_iter().zip(&others) {
            let Ok(other) = other else { continue };
            // One search after the other would leave this one out.
            if own.is_none() && tried.mains.contains(&best.0.selections.summons[0].id) { continue; }
            if other.0.priority > best.0.priority { best = other; }
        }
        // The weapons to leave out, each set once.
        // `None` stands for a skill of which only the strongest counts.
        let limited: Vec<(u32, Vec<Option<EquipRule>>)> = inv.weapons.iter().filter(|w| !inv.locked_subs.contains(&w.uid)).filter_map(|w| {
            let item = self.piece(w)?.1;
            Some((w.uid, equip_limits(item).iter().copied().map(Some).chain(counts_once(item).then_some(None)).collect::<Vec<_>>()))
        }).filter(|(_, rules)| !rules.is_empty()).collect();
        let of = |out: &dyn Fn(u32, &[Option<EquipRule>]) -> bool| limited.iter().filter(|(uid, rules)| out(*uid, rules)).map(|(uid, _)| *uid).collect::<BTreeSet<_>>();
        let rules: BTreeSet<Option<EquipRule>> = limited.iter().flat_map(|(_, rules)| rules.iter().copied()).collect();
        let mut leave: BTreeSet<_> = rules.iter().map(|rule| of(&|_, rules| rules.contains(rule))).collect();
        leave.insert(of(&|_, _| true));
        leave.remove(&BTreeSet::new());
        let mut tried = BTreeSet::new();
        let mut ahead = BTreeMap::new();
        // Without those the best team doesn't use, and again whenever that is a new set.
        loop {
            let used: BTreeSet<u32> = best.0.selections.weapons.iter().filter_map(|w| Some(self.real(w.copy_uid?))).collect();
            let unused = of(&|uid, _| !used.contains(&uid));
            // With the main summon that is best so far. All of them were compared above.
            let main = best.0.selections.summons[0].id.clone();
            let mut left = BTreeSet::new();
            let next: Vec<_> = [unused].into_iter().chain(leave.iter().cloned()).filter(|out| !out.is_empty() && !tried.contains(out) && left.insert(out.clone()))
                .map(|out| (main.clone(), out)).collect();
            let Some(now) = next.first() else { break };
            // The next few at once. If one of them changes what is best, the others only count if they still come up.
            if !ahead.contains_key(now) {
                let batch: Vec<_> = next.iter().filter(|key| !ahead.contains_key(*key)).take(AT_ONCE).cloned().collect();
                let found = spread(&batch, |(main, out)| {
                    let mut rest = Inventory { mains: vec![main.clone()], ..inv.clone() };
                    rest.weapons.retain(|w| !out.contains(&w.uid));
                    self.attempt(&rest, raid_id, ca, Search::Bounded, plan, None).ok()
                });
                ahead.extend(batch.into_iter().zip(found));
            }
            if let Some(other) = ahead.remove(now).flatten() {
                if other.0.priority > best.0.priority { best = other; }
            }
            tried.insert(now.1.clone());
        }
        best
    }

    /// `again` marks the second search, and says whether it needs grids for each attack route.
    fn attempt(&self, inv: &Inventory, raid_id: &str, ca: bool, search: Search, plan: Plan, again: Option<bool>)
        -> std::result::Result<(Build, Pruned), Miss>
    {
        self.attempt_from(inv, None, raid_id, ca, search, plan, again)
    }

    /// With `whole`, the search only sets the start, and then all of `whole` can be swapped in.
    #[allow(clippy::too_many_arguments)]
    fn attempt_from(&self, inv: &Inventory, whole: Option<&Inventory>, raid_id: &str, ca: bool, search: Search, plan: Plan, again: Option<bool>)
        -> std::result::Result<(Build, Pruned), Miss>
    {
        let raid = self.facts.raids.get(raid_id).ok_or("Unknown encounter")?;
        if inv.reserves.len() > 6 || inv.jobs.len() > 4 || (inv.mains.len() > 4 && !self.personal) || inv.sub_options.len() > 4 {
            return Err("Pilot search limit. Narrow reserve, class or summon choices.".into());
        }
        if !raid.supports(self.element) {
            return Err("No supported encounter profile for this element".into());
        }
        if search == Search::Exhaustive && (inv.front.len() > 24 || inv.weapons.len() > 32) {
            return Err("Exact search is limited to small controls".into());
        }
        let anyone = if self.personal && search == Search::Exhaustive { Some(usize::MAX) } else { again.map(|_| 3) };
        let dispel_check = raid.window.as_ref().is_some_and(|w| w.focus == Focus::Dispel);
        let pool = self.candidates(inv, raid, ca, anyone);
        if pool.len() < 3 {
            return Err(Miss { why: Shortfall::Characters, ..Miss::from("Fewer than three eligible characters with relevant verified tools") });
        }
        let (mut jobs, grid_limited) = self.equipment(inv, raid, search, again == Some(true))?;
        let prune = search != Search::Exhaustive && pool.len() > 16;
        if prune {
            for job in &mut jobs {
                job.retain_competitive(self, &pool);
            }
        }
        // Bound work even for oversized custom pools and conflicting reserve names.
        // Count invalid triples too. Never diagnose an incomplete scan as infeasible.
        let mut remaining = 2_000_000usize;
        let mut limited = false;
        let mut evaluated = 0;
        let mut best = None;
        let mut floor = [0; 7];
        // The depth of the best team, compared only between teams that reach the rest of the floor.
        let mut deepest = 0;
        let depths: Vec<_> = pool.iter().map(|p| p.tools.depth()).collect();
        // Only specialist Normal can attain the optimistic window point here.
        // All other strategies lose on coverage before assistance or gear matters.
        let normal_only = raid.window.as_ref().is_some_and(|w| w.focus == Focus::NormalOrSkill)
            && raid.debuffs.unwrap_or(0) == 0;
        // Every name once, so that the loops below compare numbers.
        let mut names: Vec<&str> = pool.iter().map(|p| p.actor.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        let name = |name: &str| names.binary_search(&name).ok();
        let named: Vec<_> = pool.iter().map(|p| name(p.actor.name.as_str())).collect();
        let grants: Vec<_> = pool.iter().map(|p| p.actor.skills.iter().any(|s| s.grant.is_some())).collect();
        'scan: for job in &jobs {
            let channel = job.gear.iter().any(|g| {
                g.priority(Strategy::Normal)[0] > 0 ||
                    (!normal_only && (g.ca_weapon || g.grid.damage_cap > 0.))
            });
            let mc = self.mc(job.class);
            let offers: Vec<_> = job.gear.iter().map(|gear| {
                let shares = gear.adjusts().then(|| (gear.share(&mc), pool.iter().map(|p| gear.share(&self.who(p.id))).collect::<Vec<_>>()));
                (gear, gear.figures(), gear.reserve_names.map(name), shares)
            }).collect();
            for i in 0..pool.len() {
                for j in i + 1..pool.len() {
                    let pair_tools = job.mc.bound_tools(pool[i].tools).bound_tools(pool[j].tools);
                    for k in j + 1..pool.len() {
                        let third = pool[k];
                        if search != Search::Exhaustive {
                            let Some(left) = remaining.checked_sub(1) else {
                                limited = true;
                                break 'scan;
                            };
                            remaining = left;
                        }
                        if prune {
                            let tools = pair_tools.bound_tools(third.tools);
                            let ceiling = tools.ceiling(raid, normal_only, ca, self.facts.interactions, channel);
                            // Many fronts tie before the depth. A grant can add to it, so those are always compared.
                            let shallow = || self.personal && ceiling == floor && !(grants[i] || grants[j] || grants[k])
                                && Tools::depth_bound([job.mc.depth(), depths[i], depths[j], depths[k]], ca, plan) < deepest;
                            if (raid.party_pressure && !tools.protect && !tools.heal) || ceiling < floor || shallow() {
                                continue;
                            }
                        }
                        if search != Search::Exhaustive {
                            let Some(left) = remaining.checked_sub(job.gear.len()) else {
                                limited = true;
                                break 'scan;
                            };
                            remaining = left;
                        }
                        let mut front = [pool[i], pool[j], third];
                        let granted = self.facts.interactions && (grants[i] || grants[j] || grants[k]);
                        if granted && !interactions::bind(&mut front) {
                            continue;
                        }
                        let [a, b, c] = [named[i], named[j], named[k]];
                        if a == b || b == c || a == c {
                            continue;
                        }
                        let summary = Summary::new(front, job.mc);
                        let mut routes = Routes::new(&summary, self.paired(&front, job.mc, ca), self.facts.interactions, ca, plan);
                        for (gear, figures, reserves, shares) in &offers {
                            if reserves.iter().any(|r| r.is_some() && [a, b, c].contains(r)) {
                                continue;
                            }
                            evaluated += 1;
                            let Some((strategy, mut rank)) = routes.rank(raid, figures) else { continue };
                            if let Some((mc, own)) = shares {
                                (rank[9], rank[10]) = gear.adjust(rank[9], rank[10], &[*mc, own[i], own[j], own[k]]);
                            }
                            if best
                                .as_ref()
                                .map_or(true, |(old, ..): &(Priority, _, _, _, _, _)| rank > *old)
                            {
                                floor.copy_from_slice(&rank[..7]);
                                deepest = rank[7];
                                best = Some((rank, strategy, front, job, *gear, summary));
                            }
                        }
                    }
                }
            }
        }
        let Some((rank, strategy, front, job, gear, t)) = best else {
            if limited {
                return Err(open("Search limit reached before finding a team. Feasibility is unknown. Narrow the choices and retry."));
            }
            let mut reason = String::from("No supported build found.");
            let mut why = Shortfall::Route;
            if raid.party_pressure
                && !pool.iter().any(|p| p.tools.protect || p.tools.heal)
                && !jobs.iter().any(|j| j.mc.protect || j.mc.heal)
            {
                why = Shortfall::Protection;
                reason.push_str(" No verified party protection or recovery.");
            } else if ca
                && !pool.iter().any(|p| p.tools.ca_self || p.tools.instant || p.tools.ca_up)
                && !jobs.iter().any(|j| j.mc.ca_up)
            {
                reason.push_str(" No active ally with a verified CA payoff or party CA buff. No qualifying fallback.");
            } else if !ca {
                reason.push_str(" Charge attacks are disabled. No qualifying normal or mixed route.");
            } else {
                reason.push_str(" No compatible attack route with the required party tools.");
            }
            if let Some(w) = &raid.window {
                reason.push_str(&format!(" Required tool check: {} (timing unverified).", w.clause));
            }
            if plan != Plan::Auto {
                // Protection is missing with any strategy.
                if why != Shortfall::Protection { why = Shortfall::Plan; }
                reason = "No supported team for this strategy and encounter in the available inventory. Try Auto.".into();
            }
            let open = grid_limited;
            if open && !self.personal {
                reason.push_str(" Equipment search was limited. Other configurations may work.");
            }
            return Err(Miss { reason, why, open });
        };
        let mut found = self.with_front(inv, raid, job, &front, &t, (rank, strategy, gear.clone()), ca, plan);
        if self.swaps && search == Search::Bounded {
            if grid_limited || !self.variants.is_empty() { found = self.swap_weapons(inv, raid, job, &front, &t, found, ca, plan, false); }
            if let Some(whole) = whole { found = self.swap_weapons(whole, raid, job, &front, &t, found, ca, plan, true); }
        }
        // Open places only took part in the search.
        let ranked_with = found.2.hand_and_subs.iter().map(|(c, _)| c.uid).collect();
        found.2.hand_and_subs.retain(|(_, w)| !w.id.is_empty());
        let (rank, strategy, gear) = (found.0, found.1, &found.2);
        let reserve = if self.personal { self.fill_reserves(inv, &front, gear.reserve) } else { gear.reserve };
        let mut decisions = Vec::new();
        let mut details = report::setup(gear, raid);
        if self.facts.interactions {
            interactions::encounter(raid, t, &mut details);
            if let Some((i, j)) = interactions::pair(&front, job.mc, strategy) {
                let names = [&job.class.name, &front[0].actor.name, &front[1].actor.name, &front[2].actor.name];
                let roles = if strategy == Strategy::Charge {
                    "charge support and CA tools"
                } else {
                    "bonus damage and multiattack tools"
                };
                decisions.push(Evidence::Synergy { message: format!(
                    "{} and {} complement each other through {roles}. Overlap is unverified.", names[i], names[j]
                ) });
            }
        }
        self.explain_configured(gear, job.class, &front, &mut details, &mut decisions);
        self.explain_limited(gear, job.class, &front, &mut details);
        let mut limits = Caveats::default();
        progression::unknown_drawbacks(gear, &mut limits);
        progression::unevaluated_costs(gear, &mut limits);
        limits.push(N::ToolAvailabilityOnly, "Tool availability only. No timing, landed debuff, damage threshold or clear is guaranteed.");
        if let Some(w) = &raid.window {
            let tool = t.window_tool(w.focus, strategy).ok_or("Missing encounter tool")?;
            let evidence = match w.focus {
                Focus::Dispel => format!("{} removal skills", t.dispels),
                Focus::Debuff => format!("{} distinct status families", t.debuffs),
                Focus::NormalOrSkill if strategy == Strategy::Normal => format!("{} triple attack sources", t.triples),
                Focus::ChargeOrSkill if strategy == Strategy::Charge => "CA route enabled".into(),
                _ => format!("{} listed skill hits across the kit", t.hits),
            };
            decisions.push(Evidence::Encounter { message: format!("Encounter tools include {tool} ({evidence}).") });
            limits.push(N::RaidConditionUnverified, format!(
                "Unverified condition: {}. No simultaneous use or threshold is assumed.",
                w.clause
            ));
        }
        if let Some(clause) = &raid.unverified_window {
            limits.push(N::RaidConditionNotRead, format!("Unsupported timing or damage condition: {clause}."));
        }
        if !raid.unmodelled.is_empty() {
            limits.push(N::RaidEffectsNotEvaluated, format!(
                "Encounter effects outside this evaluation include {}.",
                raid.unmodelled.join(", ")
            ));
        }
        for (n, p) in front.iter().enumerate() {
            if p.actor.delayed > 0 {
                limits.about(N::SkillsDelayed, &[(evaluation::SourceKind::Character, n)], Some(p.actor.delayed as f64), format!(
                    "{} has {} initially unavailable skill(s) excluded from evaluation.",
                    p.actor.name, p.actor.delayed
                ));
            }
        }
        if limited {
            limits.push(N::FrontLinesNotAllCompared, "Search limit reached. Some frontline combinations were not compared.");
        }
        if grid_limited {
            limits.push(N::EquipmentNotAllCompared, "Equipment search was limited. Other hand or grid configurations may work.");
        }
        if inv.front.len() > pool.len() {
            limits.push(N::CandidatesLeftOut, "Some candidates lack a verified stage or relevant supported skills for these settings.");
        }
        if let Some(reduction) = raid.skill_reduction {
            decisions.push(Evidence::Encounter { message: format!(
                "Skill damage is reduced by {reduction}% per level while active. Prefer a non-skill damage route."
            ) });
        }
        if let Some(goal) = raid.hits {
            decisions.push(Evidence::Encounter { message: format!(
                "Hit check {goal}. Listed multi-hit skills total {} hits across the kit.",
                t.hits
            ) });
            if t.hits < goal {
                limits.push(N::SkillHitsShort, "Listed skill hits alone fall short of the hit check.");
            }
        }
        if let Some(goal) = raid.debuffs {
            decisions.push(Evidence::Encounter { message: format!(
                "Debuff check {goal}. {} distinct recognized debuff families available.",
                t.debuffs
            ) });
            if t.debuffs < goal {
                limits.push(N::DebuffsShort, "Recognized debuff families fall short of this check.");
            }
        }
        if let Some(goal) = raid.ca_damage {
            if ca {
                limits.about(N::ChargeAttackDamageUnverified, &[], Some(goal as f64), format!("CA check {goal} damage remains unverified."));
            } else {
                limits.push(N::ChargeAttackCheckUnavailable, "CA disabled. The CA check is unavailable.");
            }
        }
        if !ca {
            decisions.push(Evidence::Strategy { message: "Charge attacks disabled. Charge tools receive no credit.".into() });
        }
        let contributors = t.contributors(raid, strategy);
        decisions.push(Evidence::Strategy { message: format!(
            "{contributors} of 3 active allies supply a strategy tool, encounter check, debuff or party safety."
        ) });
        if contributors < 3 {
            limits.push(N::LimitedUtility, "One or more slots have limited verified utility for this approach.");
        }
        match strategy {
            Strategy::Charge => {
                if t.bar > 0 {
                    decisions.push(Evidence::Strategy { message: format!(
                        "Party charge source +{}%. Actors with personal charge tools: {}.",
                        t.bar, t.charge_users
                    ) });
                }
                if t.bar == 0 {
                    limits.push(N::NoPartyChargeSupplier, "Only personal charge tools were verified. No party charge supplier.");
                }
                if gear.ca_weapon {
                    let names = gear
                        .hand_and_subs
                        .iter()
                        .enumerate()
                        .filter(|(n, (_, w))| self.supports_ca(w, *n == 0))
                        .map(|(_, (_, w))| w.name.as_str())
                        .collect::<Vec<_>>();
                    decisions.push(Evidence::Strategy { message: format!("CA damage support from {}.", names.join(", ")) });
                }
            }
            Strategy::Normal => {
                if t.echo && t.multi {
                    decisions.push(Evidence::Synergy { message: "Party multiattack buffs give party bonus damage more opportunities to apply.".into() });
                }
                if t.triples > 0 && (t.echo || t.triple_echo) {
                    decisions.push(Evidence::Synergy { message: format!(
                        "Actors with triple attacks that can benefit from bonus damage: {}.",
                        t.triples
                    ) });
                }
                if !t.echo && !t.triple_echo && t.personal_echo {
                    decisions.push(Evidence::Synergy { message: "A personal bonus damage effect accompanies guaranteed triple attacks.".into() });
                }
                if !t.multi && !t.echo && t.triples == 1 {
                    limits.push(N::OneTripleAttacker, "Normal damage depends heavily on one triple attacker.");
                }
                if t.triples >= 2 {
                    decisions.push(Evidence::Synergy { message: format!("{} actors have a triple attack source.", t.triples) });
                }
                if !t.echo && !t.triple_echo && t.multi {
                    decisions.push(Evidence::Synergy { message: "The party multiattack buff supplements the individual triple attack sources.".into() });
                }
            }
            Strategy::Mixed => {
                decisions.push(Evidence::Synergy { message: "The hit and debuff tools give stronger evidence for a mixed plan than the available attack synergies.".into() });
                limits.push(N::NoAttackPairing, "No strong specialized attack pairing was established.");
            }
        }
        let mut explain = |actor_id: &str, actor: &str, skills: Vec<&Skill>| {
            for s in skills {
                let mut parts = Vec::new();
                if dispel_check && s.dispel {
                    parts.push("buff removal".into());
                }
                if s.hits > 0 {
                    parts.push(format!("{} skill hits", s.hits));
                }
                let landing: Vec<&str> = s.debuffs.iter().map(String::as_str).filter(|name| !raid.is_immune(name)).collect();
                if !landing.is_empty() {
                    parts.push(landing.join(", "));
                }
                if s.triple_echo {
                    parts.push("party bonus damage on triple attacks".into());
                }
                if s.personal_echo {
                    parts.push("personal bonus damage".into());
                }
                if s.split > 1 {
                    parts.push(format!("{} hits per normal attack", s.split));
                }
                if ca && s.bar > 0 {
                    parts.push(format!("party charge +{}%", s.bar));
                }
                for (active, label) in [
                    (s.protect || s.cuts.contains(&raid.foe), "party protection"),
                    (s.heal, "party healing"),
                    (s.multi, "party multiattack"),
                    (s.echo, "party bonus damage"),
                    (s.triple || s.triple_skill, "triple attack"),
                    (ca && s.ca_up, "party CA boost"),
                    (ca && s.ca_self, "personal CA boost"),
                    (ca && s.instant, "instant charge"),
                ] {
                    if active {
                        parts.push(label.into());
                    }
                }
                if let Some(grant) = &s.grant {
                    if let Some(target) = front.iter().find(|p| p.id == grant.target) {
                        parts.push(format!("{} targeting {}", grant.condition, target.actor.name));
                    }
                }
                for item in &s.observations {
                    details.push(item.stat(actor, &s.name));
                    parts.push(format!("{} {} {} ({})", item.label, item.value, item.unit, item.condition));
                }
                if !parts.is_empty() {
                    decisions.push(Evidence::Skill {
                        actor_id: actor_id.into(), actor: actor.into(), source: s.source.clone(),
                        skill: s.name.clone(), effects: parts,
                    });
                }
            }
        };
        explain(
            &job.job.id, &job.class.name,
            job.class
                .own
                .iter()
                .chain(job.job.skills.iter().map(|s| &job.class.options[s]))
                .collect(),
        );
        for p in front {
            explain(p.id, &p.actor.name, p.actor.skills.iter().collect());
        }
        if raid.party_pressure {
            decisions.push(Evidence::Encounter { message: "Multi-target attacks make protection or recovery a requirement for this general-play profile.".into() });
        }
        if gear.family_count > 0 {
            decisions.push(Evidence::Encounter { message: format!(
                "{} weapons carry {} skills. The encounter adds {}% family boost.",
                gear.family_count,
                raid.family.as_deref().unwrap_or_default(),
                raid.boost.unwrap_or_default()
            ) });
        }
        let used: Vec<_> = gear.hand_and_subs.iter().map(|(_, w)| *w).collect();
        let passives = self.counted_passives(reserve.into_iter().chain(gear.front), &used);
        for id in reserve.into_iter().filter(|id| !id.is_empty()) {
            let a = &self.facts.actors[id];
            for s in &a.skills {
                if ca && s.starting_bar > 0 && s.starting_bar == gear.starting_bar {
                    decisions.push(Evidence::Skill {
                        actor_id: id.into(), actor: a.name.clone(), source: s.source.clone(), skill: s.name.clone(),
                        effects: vec![format!("{}% starting charge from reserve", s.starting_bar)],
                    });
                }
                let families: Vec<_> = self.raised(s).into_iter().zip(&passives).filter(|(_, counted)| counted.iter().any(|c| c.0 == id)).flat_map(|(f, _)| f).collect();
                if !families.is_empty() {
                    decisions.push(Evidence::Skill {
                        actor_id: id.into(), actor: a.name.clone(), source: s.source.clone(), skill: s.name.clone(),
                        effects: vec![format!("{}% boost to {} skills from reserve", s.family_passive, families.join(", "))],
                    });
                }
            }
        }
        let g = &gear.grid;
        decisions.push(Evidence::Equipment { message: format!(
            "{} can wield {}. Grid at full HP includes +{:.1}% Omega ATK and +{:.1}% EX ATK.",
            job.class.name, gear.hand_and_subs[0].1.name, g.omega, g.ex
        ) });
        for (i, slot) in ["Main", "Support"].iter().enumerate() {
            let summon = self.slot(gear.summons[i], i);
            for b in summon
                .main
                .iter()
                .filter(|b| engine::applies_to_element(b, self.element))
            {
                if b.stat == "added_hp" {
                    let description = "flat max HP per ally";
                    details.push(report::aura(format!("{slot} · {} · {description}", summon.name), b, b.condition.clone()));
                    decisions.push(Evidence::Summon { id: gear.summons[i].into(), slot: i, message: format!(
                        "{slot} {} supplies +{:.0} {description}.", summon.name, b.value
                    ) });
                    continue;
                }
                let effect = match (b.stat.as_str(), b.group.as_str()) {
                    ("aura_boost", "normal" | "omega") => "weapon skill boost",
                    ("atk", "normal" | "elemental") => "ATK",
                    ("hp", _) => "HP",
                    ("damage_cap", _) => "damage cap",
                    _ => continue,
                };
                details.push(report::aura(format!("{slot} · {} · {} {effect}", summon.name, b.group),
                    b, b.condition.clone()));
                decisions.push(Evidence::Summon { id: gear.summons[i].into(), slot: i, message: format!(
                    "{slot} {} supplies +{:.0}% {} {effect}.",
                    summon.name, b.value, b.group
                ) });
            }
        }
        let mut included = BTreeSet::new();
        for (i, id) in gear.summons.iter().enumerate().skip(2) {
            let summon = &self.summons[*id];
            for b in summon
                .sub
                .iter()
                .filter(|b| engine::applies_to_element(b, self.element))
            {
                let boost = SUB_BOOSTS.iter().position(|group| b.stat == "aura_boost" && b.group == *group);
                if (b.stat == "hp" && b.value == gear.sub_hp) || (b.stat == "damage_cap" && b.value == gear.sub_cap)
                    || (b.stat == "advantage" && b.value == gear.advantage)
                    || boost.is_some_and(|n| b.value == gear.sub_boosts[n]) {
                    // A tie still contributes only once.
                    if !included.insert((&b.stat, boost)) { continue; }
                    let effect = boost.map_or_else(|| b.stat.replace('_', " "), |_| format!("{} weapon skills", b.group));
                    details.push(report::aura(
                        format!("Sub · {} · {effect}", summon.name), b,
                        Some(match &b.condition {
                            Some(c) => format!("Strongest matching sub aura · {c}"),
                            None => "Strongest matching sub aura".into(),
                        }),
                    ));
                    decisions.push(Evidence::Summon { id: gear.summons[i].into(), slot: i, message: format!(
                        "{} provides the strongest recognized sub aura for {effect} (+{:.0}%).",
                        summon.name,
                        b.value
                    ) });
                }
            }
        }
        if strategy == Strategy::Normal && (g.double_attack > 6.5 || g.triple_attack > 3.) {
            decisions.push(Evidence::Synergy { message: format!(
                "Grid multiattack bonuses add {:.1} DA and {:.1} TA percentage points.",
                g.double_attack - 6.5,
                g.triple_attack - 3.
            ) });
        }
        limits.push(
            N::OutsideMechanics,
            "No summon calls, unparsed clauses, special grid slots or position-dependent interactions evaluated.",
        );
        let evaluation = self.explain.then(|| Box::new(self.explain(&evaluation::Chosen {
            raid, job: job.job, class: job.class, mc: job.mc, front, reserve, gear, ca, plan, strategy, rank, notices: limits.notices.clone(),
        })));
        Ok((Build {
            evaluation,
            ranked: Ranked { asked: gear.reserve.map(String::from), weapons: ranked_with, notices: limits.notices },
            selections: Selections {
                characters: front.iter().map(|p| p.id).chain(reserve.iter().copied().filter(|id| !id.is_empty()))
                    .map(|id| Selection::new(id, &self.facts.actors[id].name)).collect(),
                weapons: gear.hand_and_subs.iter().map(|(copy, w)| Selection {
                    copy_uid: (self.facts.interactions || self.personal).then_some(copy.uid),
                    ..Selection::new(&copy.id, &w.name)
                }).collect(),
                summons: gear.summons.iter().enumerate().map(|(i,id)| Selection::new(id, &self.slot(id, i).name)).collect(),
            },
            raid_id: raid_id.into(),
            class_id: job.job.id.clone(),
            encounter_digest: raid.digest.clone(),
            strategy: strategy.name().into(),
            class: job.class.name.clone(),
            skills: job.job.skills.clone(),
            front: front.iter().map(|p| format!("{} [{}]", p.actor.name, p.id)).collect(),
            reserves: reserve
                .iter()
                .filter(|id| !id.is_empty())
                .map(|id| format!("{} [{}]", self.facts.actors[*id].name, id))
                .collect(),
            weapons: gear
                .hand_and_subs
                .iter()
                .map(|(copy, w)| format!("{} [{} #{}]", w.name, w.id, copy.uid))
                .collect(),
            summons: gear
                .summons
                .iter()
                .enumerate().map(|(i,id)| format!("{} [{}]", self.slot(id, i).name, id))
                .collect(),
            reasons: decisions.iter().map(Evidence::review).collect(),
            evidence: decisions,
            details,
            limits: limits.text,
            evaluated,
            priority: rank.to_vec(),
        }, Pruned { reserves: false, equipment: grid_limited, frontline: limited }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gear() -> Gear<'static> {
        Gear {
            hand_and_subs: vec![],
            summons: vec![],
            reserve: ["a", "b"],
            reserve_names: ["first", "second"],
            grid: Default::default(),
            ca_weapon: true,
            no_bar: false,
            family_count: 0,
            starting_bar: 5,
            passives: [0; 2],
            front: [""; 3],
            sub_cap: 0.,
            sub_hp: 0.,
            advantage: 0.,
            sub_boosts: [0.; 2],
            amplified: false,
            dominion: None,
        }
    }

    #[test]
    fn setup_reports_evaluated_values_without_inventing_character_totals() {
        let raid: Encounter = serde_json::from_str(
            r#"{"digest":"fixture","foe":"fire","party_pressure":true,"hits":20}"#
        ).unwrap();
        let mut selected = gear();
        selected.grid.base_atk = 43102.;
        selected.grid.hp = 42.5;
        selected.grid.omega = 105.;
        let rows = report::setup(&selected, &raid);
        let row = |label: &str| rows.iter().find(|r| r.label == label).unwrap();
        assert_eq!(row("Character HP").value, None);
        assert_eq!(row("Character ATK").value, None);
        assert_eq!(row("Equipment ATK").value, Some(43102.));
        assert!(row("Equipment ATK").condition.is_none());
        assert_eq!(row("Max HP modifier").value, Some(42.5));
        assert_eq!(row("Omega ATK").value, Some(105.));
        assert_eq!(row("Stamina").value, Some(0.));
        assert!(row("Stamina").condition.as_ref().unwrap().contains("Full HP"));
    }

    #[test]
    fn a_matching_family_is_insufficient_without_a_supported_encounter_tool() {
        let mut raid: Encounter = serde_json::from_str(
            r#"{"digest":"fixture","foe":"light","party_pressure":true,
            "boost":60,"family":"mistfall's"}"#,
        )
        .unwrap();
        assert!(!raid.supports(Element::Dark));
        raid.window = Some(Window {
            focus: Focus::Dispel,
            clause: "test".into(),
            target: Some(3),
        });
        assert!(raid.supports(Element::Dark));
        assert!(!raid.supports(Element::Light));
        raid.family = Some("oceansoul's".into());
        assert!(!raid.supports(Element::Dark));
        raid.family = Some("mistfall's".into());
        let mut t = Summary {
            heal: true,
            triples: 2,
            ..Default::default()
        };
        assert!(t.evaluate(&raid, &gear(), false).is_none());
        t.dispels = 1;
        assert!(t.evaluate(&raid, &gear(), false).is_some());
        raid.unverified_window = Some("ambiguous counter".into());
        assert!(!raid.supports(Element::Dark));
    }

    #[test]
    fn alternative_windows_never_substitute_uses_for_hits_or_debuffs() {
        let mut t = Summary::default();
        for focus in [
            Focus::SkillDamage,
            Focus::Debuff,
            Focus::NormalOrSkill,
            Focus::ChargeOrSkill,
        ] {
            assert!(t.window_tool(focus, Strategy::Mixed).is_none());
        }
        assert!(t.window_tool(Focus::ChargeOrSkill, Strategy::Charge).is_some());
        assert!(t.window_tool(Focus::NormalOrSkill, Strategy::Normal).is_some());
        t.hits = 20;
        assert!(t.window_tool(Focus::SkillDamage, Strategy::Normal).is_some());
        assert!(t.window_tool(Focus::Debuff, Strategy::Normal).is_none());
        t.debuffs = 3;
        assert!(t.window_tool(Focus::Debuff, Strategy::Normal).is_some());
        let raid: Encounter = serde_json::from_str(
            r#"{"digest":"fixture","foe":"dark","party_pressure":false,
            "window":{"focus":"normal_or_skill","clause":"test"}}"#,
        )
        .unwrap();
        t.triples = 2;
        t.charge_buff = true;
        t.front_charge = true;
        t.bar = 30;
        assert_eq!(t.evaluate(&raid, &gear(), true).unwrap().0, Strategy::Normal);
        assert_eq!(t.evaluate_for(&raid, &gear(), true, Plan::Charge).unwrap().0, Strategy::Charge);
        assert!(t.evaluate_for(&raid, &gear(), false, Plan::Charge).is_none());
        t.triples = 0;
        assert!(t.evaluate_for(&raid, &gear(), true, Plan::Normal).is_none());
    }

    #[test]
    fn no_charge_credit_with_only_mc_or_disabled_ca() {
        let raid: Encounter =
            serde_json::from_str(r#"{"digest":"fixture","foe":"fire","party_pressure":true,"ca_damage":1000}"#)
                .unwrap();
        let mut t = Summary {
            instant: 1,
            charge_users: 1,
            ..Default::default()
        };
        assert!(t.evaluate(&raid, &gear(), true).is_none());
        t.protection = true;
        assert!(t.evaluate(&raid, &gear(), true).is_none());
        t.front_charge = true;
        t.bar = 30;
        assert!(t.evaluate(&raid, &gear(), true).is_none());
        t.front_payoff = true;
        assert!(t.evaluate(&raid, &gear(), false).is_none());
        let (route, rank) = t.evaluate(&raid, &gear(), true).unwrap();
        assert_eq!(route, Strategy::Charge);
        assert_eq!(rank[0], 0);
        t.protection = false;
        assert!(t.evaluate(&raid, &gear(), true).is_none());
        t.heal = true;
        let mut plain = gear();
        plain.ca_weapon = false;
        assert!(t.evaluate(&raid, &plain, true).is_none());
        t.charge_buff = true;
        assert!(t.evaluate(&raid, &plain, true).is_some());
    }

    #[test]
    fn classify_incidental_gauge_or_single_attacker_as_mixed_when_checks_are_stronger() {
        let raid: Encounter =
            serde_json::from_str(r#"{"digest":"fixture","foe":"fire","party_pressure":true,"hits":15,"debuffs":3}"#)
                .unwrap();
        let mut g = gear();
        g.grid.double_attack = 15.;
        let mut t = Summary {
            front_charge: true,
            bar: 10,
            hits: 15,
            debuffs: 3,
            heal: true,
            ..Default::default()
        };
        assert_eq!(t.evaluate(&raid, &g, true).unwrap().0, Strategy::Mixed);
        t.instant = 1;
        t.charge_users = 1;
        assert_eq!(t.evaluate(&raid, &g, true).unwrap().0, Strategy::Mixed);
        t.triples = 1;
        t.triple_echo = true;
        assert_eq!(t.evaluate(&raid, &g, false).unwrap().0, Strategy::Mixed);
        t.triples = 2;
        assert_eq!(t.evaluate(&raid, &g, false).unwrap().0, Strategy::Normal);
    }

    #[test]
    fn skill_hits_alone_do_not_support_a_charge_plan_under_skill_resistance() {
        let raid: Encounter =
            serde_json::from_str(r#"{"digest":"fixture","foe":"fire","party_pressure":true,"skill_reduction":8}"#)
                .unwrap();
        let mut t = Summary {
            front_charge: true,
            front_payoff: true,
            bar: 20,
            heal: true,
            ..Default::default()
        };
        t.front_tools[0].heal = true;
        t.front_tools[0].ca_self = true;
        t.front_tools[1].hits = 8;
        t.front_tools[2].hits = 16;
        assert!(t.evaluate(&raid, &gear(), true).is_none());
        t.front_tools[1].debuffs = 3;
        assert_eq!(t.evaluate(&raid, &gear(), true).unwrap().0, Strategy::Charge);
    }

    /// The row `raid_immunities` of a pack, read the way `read_facts` reads it.
    fn with_immunities(row: Option<&str>) -> BTreeMap<String, Encounter> {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE meta(key TEXT, value TEXT); INSERT INTO meta VALUES('built_at','now')").unwrap();
        if let Some(row) = row { db.execute("INSERT INTO meta VALUES('raid_immunities',?1)", [row]).unwrap(); }
        let facts = r#"{"version":2,"built_at":"now","actors":{},"classes":{},"raids":{
            "count":{"digest":"x","foe":"fire","party_pressure":false,"debuffs":2},
            "turn":{"digest":"x","foe":"fire","party_pressure":false,"window":{"focus":"debuff","clause":"","target":2}},
            "other":{"digest":"x","foe":"fire","party_pressure":false,"hits":5}}}"#;
        Catalog::read_facts(&db, facts).unwrap().raids
    }

    #[test]
    fn a_debuff_the_foe_is_confirmed_immune_to_is_no_tool() {
        let stated = r#"{"immune":["petrified"],"varies":["blind"],"phases":[{"phase":1,"name":"Foe","states":{"da down":"unknown"}}]}"#;
        let row = format!(r#"{{"version":1,"built_at":"now","raids":{{"count":{stated},"turn":{stated},"other":{stated}}}}}"#);
        let raids = with_immunities(Some(&row));
        let skills: Vec<Skill> = serde_json::from_str(
            r#"[{"debuffs":["petrified","blind"],"hits":3,"dispel":true},{"debuffs":["petrified"]},{"debuffs":["blind","da down"]}]"#).unwrap();
        for id in ["count", "turn"] {
            let raid = &raids[id];
            // One that varies or isn't stated still counts, and each status counts once.
            let tools = raid.tools(skills.iter());
            assert_eq!((tools.debuffs.count_ones(), tools.hits, tools.dispels), (2, 3, 1), "{id}");
            assert!(!raid.tools(skills[1..2].iter()).relevant(true));
            assert_eq!(raid.coverage(0, 0, raid.tools(skills[..1].iter()).debuffs.count_ones() as usize, false)[2], 1);
            assert!(raid.is_immune("petrified") && !raid.is_immune("blind") && !raid.is_immune("da down") && !raid.is_immune("poisoned"));
        }
        // This raid asks for no debuffs, so nothing changes in it.
        assert_eq!(raids["other"].tools(skills.iter()).debuffs.count_ones(), 3);
    }

    #[test]
    fn without_a_readable_row_of_this_build_no_foe_is_immune() {
        let row = |version: u32, built: &str| format!(r#"{{"version":{version},"built_at":"{built}","raids":{{"count":{{"immune":["petrified"]}}}}}}"#);
        assert_eq!(with_immunities(Some(&row(1, "now")))["count"].immune, debuff_bit("petrified"));
        for row in [None, Some(row(2, "now")), Some(row(1, "before")), Some("no json".into())] {
            assert!(with_immunities(row.as_deref()).values().all(|raid| raid.immune == 0));
        }
    }

    #[test]
    fn independent_checks_and_nonstacking_effects() {
        let skills: Vec<Skill> = serde_json::from_str(
            r#"[{"bar":20,"debuffs":["def down"],"hits":6},
            {"bar":30,"debuffs":["def down","atk down"],"hits":4}]"#,
        )
        .unwrap();
        let tools = Tools::read(skills.iter(), Element::Fire);
        assert_eq!((tools.hits, tools.bar, tools.debuffs.count_ones()), (10, 30, 2));
        let mut raid: Encounter =
            serde_json::from_str(r#"{"digest":"fixture","foe":"fire","party_pressure":false,"hits":10,"debuffs":3}"#)
                .unwrap();
        let mut t = Summary {
            hits: tools.hits,
            debuffs: 2,
            ..Default::default()
        };
        let (route, rank) = t.evaluate(&raid, &gear(), false).unwrap();
        assert_eq!(route, Strategy::Mixed);
        assert_eq!(rank[0], 1);
        raid.hits = Some(11);
        assert!(t.evaluate(&raid, &gear(), false).is_none());
        t.echo = true;
        assert!(t.evaluate(&raid, &gear(), false).is_none());
        t.multi = true;
        assert_eq!(t.evaluate(&raid, &gear(), false).unwrap().0, Strategy::Normal);
        raid.debuffs = Some(2);
        assert_eq!(t.evaluate(&raid, &gear(), false).unwrap().1[0], 1);
    }

    #[test]
    fn damage_cut_requires_the_incoming_element() {
        let cut = Skill {
            cuts: vec![Element::Wind],
            ..Default::default()
        };
        assert!(Tools::read([&cut].into_iter(), Element::Wind).protect);
        assert!(!Tools::read([&cut].into_iter(), Element::Dark).protect);
    }
}
