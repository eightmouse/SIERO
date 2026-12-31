//! Mechanical resolution of owned copies under a versioned assumption policy.
//!
//! A copy has a current state, built from what the player confirmed plus recorded assumptions
//! for what nobody said, and a potential at the highest progression SIERO supports. The two are
//! never merged. Nothing here is written to the Inventory or accepted as a confirmed P4 profile.
//! See docs/p5-contract.md.

use super::aura::{Aura, AuraText};
use super::runtime::{Blocker, Candidate, Disposition, Observation, Resolution, RuntimeCatalog};
use super::*;
use crate::inventory::{Field, Kind, SkillLevel, Transcendence};
use super::weapon_stages::{Grand, Opus, SkillGap, Skills, Sword};
use rusqlite::OptionalExtension;
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

/// Raise this whenever the same snapshot and pack could resolve differently.
pub const POLICY: &str = "p17-1";
const ATMA_ULTIMA_SKILL_LEVELS: [u32; 3] = [20, 15, 10];

/// Series that personal teams can use on top of the ordinary ones. The
/// general rules read their skills: conditions, limits, and costs that nothing rates. A weapon with
/// an unread skill stays out like any other, except that a Celestial's second skill has reviewed values at 5
/// stars. docs/p5-contract.md has the review.
const REVIEWED_SERIES: [&str; 6] = ["grand", "revans", "odious", CELESTIAL, SERAPHIC, DESTROYER];
const CELESTIAL: &str = "celestial";
const SERAPHIC: &str = "seraphic";
const DESTROYER: &str = "destroyer";
const ANKLET_SLOT: u32 = 3;

/// Takes the third skill off a Doombringer weapon, and gives the powers it can have. It does nothing until an
/// anklet gives it one. All of them only add, and nothing recorded says which one a copy has.
fn without_anklet(w: &mut GridWeapon) -> Vec<engine::KeyOption> {
    if w.series.as_deref() != Some(DESTROYER) || w.key_slots.iter().any(|(slot, _)| *slot != ANKLET_SLOT) { return vec![]; }
    let mut powers: Vec<_> = std::mem::take(&mut w.key_slots).into_iter().flat_map(|(_, options)| options).collect();
    w.chosen.clear();
    w.bonuses = w.fixed.clone();
    // Amplified damage doesn't add up with that of Seraphic weapons.
    for b in powers.iter_mut().flat_map(|o| &mut o.bonuses).filter(|b| b.stat == "damage_amp") {
        b.condition = Some(b.condition.iter().map(String::as_str).chain([weapon_stages::AMPLIFY_ONCE]).collect::<Vec<_>>().join(";"));
    }
    powers
}

/// The highest stage any reviewed rule covers. A finished transcendence counts as 6 in the pack.
const HIGHEST_STAGE: i64 = 5;

/// D2.1 found more than one form behind these IDs, or none it could match to a page. The pack
/// keeps no form, so ownership alone doesn't say which abilities the player has.
const UNRESOLVED_FORMS: [&str; 4] = ["3040088000", "3040101000", "3040377000", "3040580000"];

/// Where a value in a profile comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis<T> {
    Confirmed,
    /// The player confirmed nothing. `unverified` is an old value nobody confirmed.
    Assumed { unverified: Option<T> },
    /// The player confirmed a lower value. Only a potential contains this.
    Upgrade { from: T },
    /// The player has more. This is the highest value SIERO can evaluate.
    Lowered { from: T },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Setting<T> {
    pub value: T,
    pub basis: Basis<T>,
}

/// Something the profile leaves out. None of these is a zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Limit {
    /// The item can go further than any reviewed rule covers.
    TranscendenceNotSupported,
    /// Whether the copy is transcended is not known. This is not "not transcended".
    TranscendenceUnknown,
    /// The copy is transcended and counts at 5 stars. What the transcendence adds is left out.
    TranscendenceLeftOut,
    /// The skill an anklet gives isn't stated, or has no values below 5 stars. It is left out.
    AnkletSkillLeftOut,
    /// A skill that only adds something and has no values. It is left out.
    SkillLeftOut,
    /// Skills the player didn't state. The copy counts with supported ones, and may have others.
    SkillsAssumed,
    /// The pack gives the values of the highest stage without naming their level.
    LevelNotStated,
    PlusMarksNotModelled,
    AwakeningNotModelled,
    ExtrasNotModelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityGap {
    /// Unlocks at this level, which the profile doesn't reach.
    Locked(u32),
    /// Needs something a level alone doesn't prove, such as an episode.
    UnlockNotProven,
    /// The pack doesn't identify one ability or one form.
    Ambiguous,
}

/// One selectable skill of a weapon in the team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeaponSkill {
    pub slot: u32,
    /// `None` if nobody knows which skill it is.
    pub key: Option<String>,
    pub name: Option<String>,
    pub basis: SkillBasis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillBasis {
    /// The player stated it.
    Confirmed,
    /// Nobody stated it. The copy may have another one.
    Assumed,
    /// Not evaluated. The rest of the weapon counts.
    LeftOut,
}

/// What the engine can use. Weapons and summons carry the same values as the reviewed pack
/// profile. Abilities are the engine's source keys, base effects only.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mechanics {
    Character { abilities: Vec<String>, withheld: Vec<(String, AbilityGap)> },
    Weapon(GridWeapon),
    Summon { atk: f64, main: Aura, sub: Aura },
}

#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    pub uncap: Setting<u32>,
    /// Missing when the pack doesn't state it.
    pub level: Option<Setting<u32>>,
    /// Weapons only.
    pub skill_level: Option<Setting<u32>>,
    pub mechanics: Mechanics,
    pub limits: Vec<Limit>,
}

impl Profile {
    fn same_state(&self, other: &Self) -> bool {
        let of = |p: &Self| (p.uncap.value, p.level.map(|s| s.value), p.skill_level.map(|s| s.value));
        of(self) == of(other)
    }
}

/// Why the copy can't be evaluated as it is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gap {
    /// There is a value nobody confirmed, and it isn't the one that would be assumed.
    Unconfirmed(Field),
    /// No reviewed values exist for this uncap.
    NoValuesAtUncap(u32),
    /// No reviewed values exist for this level.
    NoValuesAtLevel(u32),
    /// The highest level at this uncap isn't documented, so it can't be assumed.
    LevelCapUnknown(u32),
    /// The confirmed level is below the cap of the uncap that would be assumed.
    UncapUnknownAtLevel(u32),
    /// No exact documented value exists at this skill level.
    NoValuesAtSkillLevel(u32),
}

/// Why SIERO has no mechanics for an item, whatever its progression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unsupported {
    Rarity,
    Element,
    Transcended,
    /// Every value in the pack belongs to a finished transcendence, and no reviewed value exists below it.
    OnlyTranscendedValues,
    Series(String),
    SelectableSkills,
    UnreadSkills,
    NoReadableSkill,
    SkillCondition,
    NoAttack,
    MissingFromFacts,
    /// The stated skills don't describe this copy.
    StatedSkills(Vec<SkillGap>),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// See the candidate's disposition.
    Withheld,
    Unsupported(Vec<Unsupported>),
    /// Confirmed values that can't belong to the same copy.
    Contradictory(Vec<Field>),
    Resolved {
        /// The checked identity the engine uses for this copy.
        uid: u32,
        current: std::result::Result<Box<Profile>, Vec<Gap>>,
        /// The highest supported state, when the current one isn't already that.
        potential: Option<Box<Profile>>,
    },
}

#[derive(Debug, Serialize)]
pub struct Asset {
    pub candidate: Candidate,
    pub state: State,
}

#[derive(Debug, Serialize)]
pub struct Assets {
    pub policy: &'static str,
    pub inventory_revision: i64,
    pub catalog_built_at: String,
    pub facts_version: u32,
    pub assets: Vec<Asset>,
    /// The ways to fill the selectable skills nobody stated, by copy. The state of the copy has the first.
    #[serde(skip)]
    pub(super) assumed: BTreeMap<u32, Vec<Skills>>,
}

/// A selectable skill the catalog lists. Listing one says nothing about what a copy has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub slot: i64,
    pub key: String,
    pub upgrade: i64,
    pub unlock_level: i64,
    /// The stars from which a copy has this slot. 0 means that no limit is known.
    pub from_uncap: u32,
    /// The copy counts without this slot too, and leaves out what it would add.
    pub optional: bool,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobGap {
    UnknownClass,
    NoClassSkills,
    TooManySkills,
    RepeatedSkill(String),
    NotAnOption(String),
    /// The Inventory doesn't record class unlocks, and they are never assumed.
    UnlockNotConfirmed(String),
}

enum Ability {
    From(u32),
    Not(AbilityGap),
}
struct Kit {
    element: Element,
    abilities: Vec<(String, Ability)>,
}
struct Arm {
    element: Element,
    item: GridWeapon,
    /// Exact points of a single documented ATK skill. Empty when the rule doesn't apply.
    curve: Vec<(u32, f64)>,
    /// Reviewed values that replace the pack's skills.
    grand: Option<Grand>,
    /// The weapon at lower uncaps, where the pack has its ATK and an effect for every skill.
    lower: BTreeMap<u32, GridWeapon>,
}
struct Stone {
    top: u32,
    atk: f64,
    main: Aura,
    sub: Aura,
    /// ATK, main and sub aura at lower uncaps, where the pack has the ATK and the main aura.
    lower: BTreeMap<u32, (f64, Aura, Aura)>,
}

/// The uncaps with a value of their own below the highest. Level 1 and a transcended state aren't
/// among them.
const LOWER_STAGES: std::ops::RangeInclusive<u32> = 3..=4;

/// Everything resolution needs, read once from the pack.
pub struct Rules {
    pub catalog: RuntimeCatalog,
    pub(super) facts: Facts,
    /// Only explains finished teams.
    pub(super) timing: Option<super::needs::Evidence>,
    /// Name and unlock of the abilities in `timing`.
    timed: HashMap<String, (String, Ability)>,
    kits: HashMap<String, Kit>,
    arms: HashMap<String, std::result::Result<Arm, Vec<Unsupported>>>,
    stones: HashMap<String, std::result::Result<Stone, Vec<Unsupported>>>,
    /// Every item with an element, usable or not.
    elements: HashMap<(Kind, String), Element>,
    /// Name and element.
    summons: HashMap<String, (String, Element)>,
    /// Usable summons with a sub aura that SIERO can't evaluate, and the elements its text names.
    unread_subs: HashMap<String, Vec<Element>>,
    /// Summons whose lower stages come from reviewed evidence instead of the pack.
    staged: HashMap<String, stages::Stages>,
    /// Swords whose skills a request can state, with the pack's ATK.
    swords: BTreeMap<String, (Sword, GridWeapon)>,
    /// Empty for packs without values below a transcendence.
    opus: BTreeMap<String, Opus>,
    /// What an anklet can give the third skill of a weapon. Stating it is optional.
    anklets: BTreeMap<String, Vec<engine::KeyOption>>,
    /// HP of weapons and summons at the state of the pack's ATK.
    hp: HashMap<(Kind, String), f64>,
    /// HP of weapons and summons by uncap.
    lower_hp: HashMap<(String, u32), f64>,
    pub(super) races: BTreeMap<String, Vec<String>>,
    pub(super) specialties: BTreeMap<String, Vec<String>>,
    choices: HashMap<String, Vec<Choice>>,
    pub(super) index: evaluation::Index,
    /// Weapons that count without a skill that only adds something, as keys of the index.
    pub(super) left_out: HashSet<String>,
}

/// The unlock level, only when the text names nothing else. "⇧" and "⇮" introduce later
/// enhancements, which the base ability doesn't need. No source says whether a level 100
/// ability also needs its episode, so a level doesn't prove that one.
fn unlock(text: &str) -> Ability {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    match first.trim().strip_prefix("Lvl ").and_then(|n| n.parse().ok()) {
        Some(level) if level < 100 && (rest.is_empty() || rest.starts_with(['⇧', '⇮'])) => Ability::From(level),
        _ => Ability::Not(AbilityGap::UnlockNotProven),
    }
}

/// The highest level at an uncap, where a reviewed rule states it.
fn level_cap(kind: Kind, stars: u32) -> Option<u32> {
    match (kind, stars) {
        (Kind::Weapon, 3) => Some(100),
        (Kind::Weapon, 4) => Some(150),
        (Kind::Weapon, 5) => Some(200),
        (Kind::Character, 4) => Some(80),
        (Kind::Character, 5) => Some(100),
        _ => None,
    }
}

/// A level that is certainly too high for an uncap. Weaker than the cap, so it only refutes.
pub(super) fn level_bound(kind: Kind, stars: u32) -> Option<u32> {
    match (kind, stars) {
        (Kind::Weapon, 0..=2) => Some(100),
        (Kind::Character, 0..=3) => Some([40, 50, 60, 80][stars as usize]),
        _ => level_cap(kind, stars),
    }
}

/// The loader walks a hash map, so a weapon's skills come in a different order each run.
fn in_order(item: &mut GridWeapon) {
    for list in [&mut item.bonuses, &mut item.fixed] {
        list.sort_by_cached_key(|b| format!("{b:?}"));
    }
    item.families.sort();
}

impl Rules {
    pub fn load(game: &Connection) -> Result<Self> {
        let json: String = game.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let facts = Catalog::read_facts(game, &json)?;
        Self::read(game, facts).map_err(|e| e.to_string())
    }

    fn read(game: &Connection, facts: Facts) -> crate::Result<Self> {
        let mut texts: HashMap<String, Vec<(String, String)>> = HashMap::new();
        let mut query = game.prepare("SELECT character_id,kind,ix,name,COALESCE(obtain,'') FROM character_skills")?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? {
            let key = format!("{}:{}:{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?);
            texts.entry(key).or_default().push((r.get(3)?, r.get(4)?));
        }
        let kits = facts.actors.iter().map(|(id, actor)| {
            let abilities = actor.skills.iter().map(|s| (s.source.clone(), match texts.get(&s.source).map(Vec::as_slice) {
                Some([(name, text)]) if *name == s.name && !UNRESOLVED_FORMS.contains(&id.as_str()) => unlock(text),
                _ => Ability::Not(AbilityGap::Ambiguous),
            })).collect();
            (id.clone(), Kit { element: actor.element, abilities })
        }).collect();
        let timing: Option<String> = game.query_row("SELECT value FROM meta WHERE key=?1", [super::needs::KEY], |r| r.get(0)).optional()?;
        let timing = timing.and_then(|json| super::needs::Evidence::read(&json, &facts.built_at));
        let timed = timing.iter().flat_map(|t| t.skills()).filter_map(|key| {
            let list = texts.get(key)?;
            let unclear = list.len() != 1 || UNRESOLVED_FORMS.iter().any(|id| key.starts_with(id));
            Some((key.clone(), (list[0].0.clone(), if unclear { Ability::Not(AbilityGap::Ambiguous) } else { unlock(&list[0].1) })))
        }).collect();

        // The consumer rule of P4.1: one active base skill, and only documented points.
        let mut curves: HashMap<String, Vec<Option<Vec<(u32, f64)>>>> = HashMap::new();
        let mut query = game.prepare("SELECT s.weapon_id,s.slot,s.unlock_level,e.stat,e.value_json,e.certainty
            FROM weapon_skills s LEFT JOIN effects e ON e.source_kind='weapon_skill'
            AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level")?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? {
            let (stat, certainty): (Option<String>, Option<String>) = (r.get(3)?, r.get(5)?);
            let simple = (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?) == (1, 0)
                && stat.as_deref() == Some("atk") && certainty.as_deref() == Some("documented");
            let points = r.get::<_, Option<String>>(4)?.filter(|_| simple).and_then(|json| points(&json));
            curves.entry(r.get(0)?).or_default().push(points);
        }

        let mut choices: HashMap<String, Vec<Choice>> = HashMap::new();
        let mut query = game.prepare("SELECT weapon_id,ix,key,upgrade,unlock_level,name FROM weapon_skill_options
            ORDER BY weapon_id,ix,length(key),key,upgrade")?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? {
            choices.entry(r.get(0)?).or_default().push(Choice {
                slot: r.get(1)?, key: r.get(2)?, upgrade: r.get(3)?, unlock_level: r.get(4)?, from_uncap: 0, optional: false, name: r.get(5)?,
            });
        }

        let (mut grands, mut reviewed) = weapon_stages::load();
        let mut swords = BTreeMap::new();
        let mut arms = HashMap::new();
        let mut anklets = BTreeMap::new();
        // Skills the pack doesn't read, by weapon.
        let mut added = Vec::new();
        let mut blessings: HashMap<String, String> = game.prepare("SELECT s.weapon_id,s.description FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id
            WHERE w.series=?1 AND s.slot=1 AND s.description IS NOT NULL")?.query_map([SERAPHIC], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        // The skills without any value, with the level they unlock at.
        let mut unread: HashMap<String, Vec<(i64, String)>> = HashMap::new();
        let mut query = game.prepare("SELECT s.weapon_id,s.unlock_level,COALESCE(s.description,'') FROM weapon_skills s WHERE lower(COALESCE(s.icon,'')) NOT LIKE '%blank%'
            AND NOT EXISTS(SELECT 1 FROM effects e WHERE e.source_kind='weapon_skill' AND e.source_id=s.weapon_id||':'||s.slot||':'||s.unlock_level)")?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? { unread.entry(r.get(0)?).or_default().push((r.get(1)?, r.get(2)?)); }
        let mut left_out = HashSet::new();
        // Goes on without them if they only add something. The count has to agree, so that every one of them was checked.
        let mut go_without = |item: &mut GridWeapon, uncap: Option<u32>| {
            let reached = uncap.map_or(i64::MAX, engine::max_level);
            let texts: Vec<_> = unread.get(&item.id).into_iter().flatten().filter(|s| s.0 <= reached).collect();
            if item.unread_skills == 0 || !item.key_slots.is_empty() || texts.len() != item.unread_skills as usize || !texts.iter().all(|s| crate::skill_text::only_adds(&s.1)) { return; }
            (item.unread_skills, item.base_unread) = (0, 0);
            left_out.insert(evaluation::Index::weapon_key(&item.id, uncap));
        };
        let mut query = game.prepare("SELECT id,rarity,max_uncap,series,element FROM weapons")?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? {
            // The skills were reviewed for this many stars.
            if reviewed.get(&r.get::<_, String>(0)?).is_some_and(|s| i64::from(s.stars) != r.get::<_, i64>(2).unwrap_or_default()) {
                reviewed.remove(&r.get::<_, String>(0)?);
            }
            let mut why = Vec::new();
            if r.get::<_, String>(1)? != "SSR" { why.push(Unsupported::Rarity); }
            if r.get::<_, String>(4)? == "any" { why.push(Unsupported::Element); }
            if r.get::<_, i64>(2)? > HIGHEST_STAGE { why.push(Unsupported::OnlyTranscendedValues); }
            let own_values = grands.contains_key(&r.get::<_, String>(0)?);
            let grand = own_values && r.get::<_, i64>(2)? == i64::from(Grand::STARS);
            let usable = |s: &str| ORDINARY_SERIES.contains(&s) || (REVIEWED_SERIES.contains(&s) && (grand || !own_values));
            if let Some(series) = r.get::<_, Option<String>>(3)?.filter(|s| !usable(s)) {
                why.push(Unsupported::Series(series));
            }
            arms.insert(r.get::<_, String>(0)?, Err(why));
        }
        for element in Element::PLAYABLE {
            for mut item in engine::load_weapons(game, element)? {
                let Some(entry) = arms.get_mut(&item.id) else { continue };
                if let Some(sword) = reviewed.remove(&item.id).filter(|s| s.element == element) {
                    // Nothing of the pack's defaults may stay.
                    let blank = item.without_skills();
                    let listed = choices.entry(item.id.clone()).or_default();
                    listed.extend(sword.without_key().map(|(slot, name)| Choice {
                        slot: slot.into(), key: weapon_stages::NO_KEY.into(), upgrade: 0, unlock_level: 0, from_uncap: 0, optional: false, name: name.into(),
                    }));
                    listed.sort_by_key(|c| (c.slot, c.key != weapon_stages::NO_KEY));
                    swords.insert(item.id.clone(), (sword, blank));
                }
                if let Err(why) = entry {
                    // The engine loads these once for every element.
                    if why.contains(&Unsupported::Element) { continue }
                    let grand = grands.remove(&item.id).filter(|g| why.is_empty() && g.element == element);
                    if let Some(list) = grand.as_ref().and_then(|g| g.bonuses(item.skill_level)) {
                        item.bonuses = list.into_iter().map(|(_, b)| b).collect();
                        item.fixed = item.bonuses.clone();
                        // The reviewed list is complete, whatever the pack couldn't read.
                        (item.unread_skills, item.base_unread) = (0, 0);
                    }
                    let powers = without_anklet(&mut item);
                    // Both stages of the second skill are missing, and nothing else. Otherwise it isn't the reviewed weapon.
                    let new = match item.series.as_deref() {
                        Some(CELESTIAL) if item.unread_skills == 2 => Some(weapon_stages::celestial(&item.weapon_type)),
                        // Only the first skill. The other one is an ordinary boost.
                        Some(SERAPHIC) if item.unread_skills == 1 => blessings.remove(&item.id)
                            .and_then(|text| weapon_stages::seraphic(element, &text)).map(|v| vec![weapon_stages::amplify(v)]),
                        _ => None,
                    };
                    if let Some(new) = new {
                        item.bonuses.extend(new.iter().cloned());
                        item.fixed = item.bonuses.clone();
                        (item.unread_skills, item.base_unread) = (0, 0);
                        added.push((item.id.clone(), new));
                    }
                    go_without(&mut item, None);
                    why.extend(unsupported_skills(&item));
                    if why.is_empty() {
                        if !powers.is_empty() { anklets.insert(item.id.clone(), powers); }
                        in_order(&mut item);
                        let curve = match curves.get_mut(&item.id).map(Vec::as_mut_slice) {
                            Some([Some(points)]) if engine::only_gain(&mut item.bonuses).is_some() => std::mem::take(points),
                            _ => vec![],
                        };
                        *entry = Ok(Arm { element, item, curve, grand, lower: BTreeMap::new() });
                    }
                }
            }
        }
        for uncap in LOWER_STAGES {
            for element in Element::PLAYABLE {
                for mut item in engine::load_weapons_at(game, element, uncap)? {
                    let Some(Ok(arm)) = arms.get_mut(&item.id) else { continue };
                    // Reviewed values replace the pack's, and they belong to the highest uncap.
                    without_anklet(&mut item);
                    go_without(&mut item, Some(uncap));
                    if arm.element != element || arm.grand.is_some() || !unsupported_skills(&item).is_empty() { continue; }
                    in_order(&mut item);
                    arm.lower.insert(uncap, item);
                }
            }
        }
        // The pack doesn't read the first skill of Draconic weapons. `false` for any other weapon.
        let mut first_skill = |item: &mut GridWeapon, uncap: Option<u32>| {
            if !item.series.as_deref().is_some_and(|s| weapon_stages::DRACONIC.contains(&s)) || !item.fixed.is_empty() { return false; }
            item.fixed = vec![weapon_stages::draconic(item.skill_level)];
            (item.unread_skills, item.base_unread) = (0, 0);
            added.push((evaluation::Index::weapon_key(&item.id, uncap), item.fixed.clone()));
            true
        };
        let mut opus: BTreeMap<String, Opus> = BTreeMap::new();
        // What their selectable slots are called before the player chooses something.
        let mut unused: HashMap<String, BTreeMap<u32, String>> = HashMap::new();
        let mut query = game.prepare("SELECT s.weapon_id,s.slot,s.name FROM weapon_skills s JOIN weapons w ON w.id=s.weapon_id
            WHERE w.series IN ('dark opus','draconic','draconicprovenance') AND EXISTS(SELECT 1 FROM weapon_skill_options o WHERE o.weapon_id=s.weapon_id AND o.ix=s.slot)")?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? { unused.entry(r.get(0)?).or_default().insert(r.get(1)?, r.get(2)?); }
        let unused = |id: &str| unused.get(id).cloned().unwrap_or_default();
        for (uncap, skill_level) in (3..=HIGHEST_STAGE as u32).flat_map(|n| [10, 15, 20].map(|s| (n, s))).filter(|(n, s)| *s <= engine::skill_level_for_uncap(*n)) {
            for element in Element::PLAYABLE {
                for mut item in engine::load_weapons_with(game, element, uncap, skill_level)? {
                    if item.series.as_deref() == Some("dark opus") {
                        if item.base_unread > 0 { continue; }
                    } else if skill_level != engine::skill_level_for_uncap(uncap) || !first_skill(&mut item, Some(uncap)) { continue; }
                    in_order(&mut item);
                    let names = unused(&item.id);
                    opus.entry(item.id.clone()).or_insert_with(|| Opus::new(element)).add(uncap, item, &names);
                }
            }
        }
        for element in Element::PLAYABLE {
            for mut item in engine::load_weapons(game, element)? {
                if engine::skill_level_for_uncap(HIGHEST_STAGE as u32) != item.skill_level || !first_skill(&mut item, None) { continue; }
                in_order(&mut item);
                let names = unused(&item.id);
                opus.entry(item.id.clone()).or_insert_with(|| Opus::new(element)).add_top(HIGHEST_STAGE as u32, item, &names);
            }
        }
        opus.retain(|_, o| o.has(HIGHEST_STAGE as u32));
        for (id, o) in &opus {
            let listed = choices.entry(id.clone()).or_default();
            listed.extend(unused(id).into_iter().map(|(slot, name)| Choice {
                slot: slot.into(), key: weapon_stages::NO_KEY.into(), upgrade: 0, unlock_level: 0, from_uncap: 0, optional: false, name,
            }));
            listed.sort_by_key(|c| (c.slot, c.key != weapon_stages::NO_KEY));
            for c in choices.get_mut(id).into_iter().flatten() {
                c.from_uncap = u32::try_from(c.slot).ok().and_then(|slot| o.opens(slot)).unwrap_or(0);
            }
        }
        // At 4 stars the slot is open, but its power reaches only the main character and never counts.
        for id in anklets.keys() {
            for c in choices.get_mut(id).into_iter().flatten() { (c.from_uncap, c.optional) = (HIGHEST_STAGE as u32, true); }
        }
        // Anything the engine didn't load has no element it can play.
        for entry in arms.values_mut() {
            if let Err(why) = entry {
                if why.is_empty() { why.push(Unsupported::Element); }
            }
        }

        // HP of weapons and summons at each uncap, where the pack has it.
        let mut lower_hp: HashMap<(String, u32), f64> = HashMap::new();
        let mut lower_stones: HashMap<String, BTreeMap<u32, (f64, Aura, Aura)>> = HashMap::new();
        if engine::has_table(game, "equipment_stats")? {
            let mut auras = aura::load_stages(game)?;
            let mut query = game.prepare("SELECT id,uncap,hp,atk,kind='summon' FROM equipment_stats WHERE atk>0")?;
            let mut rows = query.query([])?;
            while let Some(r) = rows.next()? {
                let key: (String, u32) = (r.get(0)?, r.get(1)?);
                if let Some((main, sub)) = auras.remove(&key).filter(|_| r.get(4).unwrap_or(false) && LOWER_STAGES.contains(&key.1)) {
                    lower_stones.entry(key.0.clone()).or_default().insert(key.1, (r.get::<_, i64>(3)? as f64, main, sub));
                }
                lower_hp.insert(key, r.get::<_, i64>(2)? as f64);
            }
        }
        let (mut stones, mut summons, mut unread_subs) = (HashMap::new(), HashMap::new(), HashMap::new());
        let mut query = game.prepare("SELECT id,rarity,element,max_uncap,COALESCE(atk_max,0),aura,sub_aura,name FROM summons")?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let atk = r.get::<_, i64>(4)? as f64;
            let why: Vec<_> = [
                (r.get::<_, String>(1)? != "SSR", Unsupported::Rarity),
                (r.get::<_, String>(2)? == "any", Unsupported::Element),
                (r.get::<_, i64>(3)? > HIGHEST_STAGE, Unsupported::OnlyTranscendedValues),
                (atk <= 0., Unsupported::NoAttack),
            ].into_iter().filter_map(|(found, reason)| found.then_some(reason)).collect();
            let stone = if why.is_empty() {
                let top = r.get(3)?;
                let mut lower = lower_stones.remove(&id).unwrap_or_default();
                lower.retain(|uncap, _| *uncap < top);
                Ok(Stone { top, atk, lower, main: aura::load(game, &id, "main")?, sub: aura::load(game, &id, "sub")? })
            } else { Err(why) };
            if let Ok(element) = serde_json::from_value(r.get::<_, String>(2)?.into()) {
                summons.insert(id.clone(), (r.get(7)?, element));
            }
            if stone.as_ref().is_ok_and(|s: &Stone| s.sub.effects.is_empty()) {
                let text = r.get::<_, Option<String>>(6)?.unwrap_or_default().to_lowercase();
                let words: BTreeSet<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
                let named = Element::PLAYABLE.into_iter().filter(|e| serde_json::to_value(e).is_ok_and(|v| v.as_str().is_some_and(|v| words.contains(v))));
                if !text.trim().is_empty() { unread_subs.insert(id.clone(), named.collect()); }
            }
            stones.insert(id, stone);
        }
        let mut index = evaluation::Index::load(game, None)?;
        if !lower_hp.is_empty() { for uncap in 3..=HIGHEST_STAGE as u32 { index.add_stage(game, uncap)?; } }
        for (id, new) in &added { index.fill(id, new); }
        for (id, arm) in &arms {
            let Ok(Arm { grand: Some(g), item, .. }) = arm else { continue };
            index.replace(id, g.bonuses(item.skill_level).expect("the values were just read"));
        }
        let mut hp = HashMap::new();
        for (kind, table) in [(Kind::Weapon, "weapons"), (Kind::Summon, "summons")] {
            let mut query = game.prepare(&format!("SELECT id,hp_max FROM {table} WHERE hp_max>0"))?;
            let mut rows = query.query([])?;
            while let Some(r) = rows.next()? { hp.insert((kind, r.get(0)?), r.get::<_, i64>(1)? as f64); }
        }
        let mut elements = HashMap::new();
        for (kind, table) in [(Kind::Character, "characters"), (Kind::Weapon, "weapons"), (Kind::Summon, "summons")] {
            let mut query = game.prepare(&format!("SELECT id,element FROM {table}"))?;
            let mut rows = query.query([])?;
            while let Some(r) = rows.next()? {
                if let Ok(element) = serde_json::from_value(r.get::<_, String>(1)?.into()) { elements.insert((kind, r.get(0)?), element); }
            }
        }
        Ok(Self {
            timing, timed,
            hp, lower_hp, elements,
            catalog: RuntimeCatalog::load(game)?, races: races(game)?, specialties: specialties(game)?,
            facts, kits, arms, stones, summons, unread_subs, staged: stages::load(), swords, opus, anklets, choices, index, left_out,
        })
    }

    /// Every selectable skill the catalog lists for a weapon, for later comparison. Never a default.
    pub fn choices(&self, weapon: &str) -> &[Choice] {
        self.choices.get(weapon).map_or(&[], Vec::as_slice)
    }

    /// The element of an encounter SIERO supports.
    pub(super) fn encounter(&self, raid: &str) -> Option<Element> {
        desktop::profile(raid, self.facts.raids.get(raid)?).map(|(element, _)| element)
    }

    /// The element of an item with mechanics.
    pub(super) fn element(&self, kind: Kind, id: &str) -> Option<Element> {
        match kind {
            Kind::Character => self.kits.get(id).map(|k| k.element),
            Kind::Weapon => self.swords.get(id).map(|(s, _)| s.element).or_else(|| self.opus.get(id).map(|o| o.element)).or_else(|| self.arms.get(id)?.as_ref().ok().map(|a| a.element)),
            Kind::Summon => self.summons.get(id).map(|s| s.1),
        }
    }

    /// Whether a weapon does the same in a grid of another element. The rest of the catalog isn't reviewed for
    /// this: the pack leaves the element out of many effects whose text names one.
    pub(super) fn any_element(&self, weapon: &str) -> bool {
        self.swords.contains_key(weapon) || self.arms.get(weapon).and_then(|a| a.as_ref().ok()).is_some_and(|a| a.item.series.as_deref() == Some(CELESTIAL))
    }

    /// Whether a usable summon has a sub aura that could reach this element and that SIERO can't evaluate.
    pub(super) fn unread_sub(&self, summon: &str, element: Element) -> bool {
        self.unread_subs.get(summon).is_some_and(|named| named.is_empty() || named.contains(&element))
    }

    /// Whether a usable weapon also takes something away.
    #[cfg(test)]
    pub(super) fn arms_cost(&self, id: &str) -> bool {
        self.arms[id].as_ref().is_ok_and(|a| a.item.bonuses.iter().any(|b| b.value < 0.))
    }

    #[cfg(test)]
    pub(super) fn arm(&self, id: &str) -> &GridWeapon { &self.arms[id].as_ref().unwrap().item }

    /// Puts a usable weapon into another series.
    #[cfg(test)]
    pub(super) fn set_series(&mut self, id: &str, series: &str) {
        self.arms.get_mut(id).unwrap().as_mut().unwrap().item.series = Some(series.into());
    }

    #[cfg(test)]
    pub(super) fn add_bonus(&mut self, id: &str, bonus: Bonus) {
        self.arms.get_mut(id).unwrap().as_mut().unwrap().item.bonuses.push(bonus);
    }

    /// The element of any item in the catalog, whether or not SIERO can use it.
    pub(super) fn catalog_element(&self, kind: Kind, id: &str) -> Option<Element> {
        self.elements.get(&(kind, id.to_string())).copied()
    }

    pub(super) fn summon_name(&self, id: &str) -> Option<&str> {
        self.summons.get(id).map(|s| s.0.as_str())
    }

    /// Every summon with mechanics, and the uncaps a friend can lend it at.
    pub(super) fn supports(&self) -> impl Iterator<Item = (&str, &str, Element, Vec<u32>)> {
        self.summons.iter().filter_map(|(id, (name, element))| {
            let stars = match self.staged.get(id) {
                Some(s) => s.stars(),
                None => vec![self.stones.get(id)?.as_ref().ok()?.top],
            };
            Some((id.as_str(), name.as_str(), *element, stars))
        })
    }

    pub(super) fn summon(&self, id: &str) -> Option<&str> { self.summons.get(id).map(|(name, _)| name.as_str()) }

    /// The weapons whose skills can be stated, with the skills that have published values.
    pub(super) fn stated_skills(&self) -> impl Iterator<Item = (&str, Vec<&Choice>)> {
        self.swords.iter().map(|(id, (sword, _))| {
            // A skill in one slot may only lack its partner in the other.
            let known = |c: &&Choice| u32::try_from(c.slot).is_ok_and(|slot| {
                sword.gaps(&[(slot, c.key.clone())].into()).iter().all(|g| matches!(g, SkillGap::NotStated(_)))
            });
            (id.as_str(), self.choices(id).iter().filter(known).collect())
        }).chain(self.opus.iter().map(|(id, opus)| {
            let known = |c: &&Choice| c.upgrade == 0 && u32::try_from(c.slot).is_ok_and(|slot| opus.knows(slot, &c.key));
            (id.as_str(), self.choices(id).iter().filter(known).collect())
        })).chain(self.anklets.iter().map(|(id, powers)| {
            // The one that reaches all allies.
            let known = |c: &&Choice| c.upgrade == 1 && c.slot == i64::from(ANKLET_SLOT) && powers.iter().any(|o| o.key == c.key);
            (id.as_str(), self.choices(id).iter().filter(known).collect())
        }))
    }

    /// The main aura of a summon a friend lends at this uncap, or the uncaps that have one.
    pub(super) fn support(&self, id: &str, uncap: u32) -> std::result::Result<std::result::Result<Aura, Vec<u32>>, Vec<Unsupported>> {
        if let Some(s) = self.staged.get(id) { return Ok(s.aura(uncap).ok_or_else(|| s.stars())); }
        let stone = self.stones.get(id).ok_or(vec![Unsupported::MissingFromFacts])?.as_ref().map_err(Vec::clone)?;
        Ok(if stone.top == uncap { Ok(stone.main.clone()) } else { Err(vec![stone.top]) })
    }

    /// One encounter, some classes, and the given characters with only the given abilities.
    pub(super) fn scoped_facts<'a>(&self, raid: &str, classes: impl Iterator<Item = &'a str>,
                                   actors: &BTreeMap<String, (u32, BTreeSet<String>)>) -> Facts {
        Facts {
            interactions: false,
            version: self.facts.version,
            built_at: self.facts.built_at.clone(),
            actors: actors.iter().filter_map(|(id, (uncap, granted))| {
                let mut actor = self.facts.actors.get(id)?.clone();
                actor.uncap = *uncap;
                actor.skills.retain(|s| granted.contains(&s.source));
                Some((id.clone(), actor))
            }).collect(),
            classes: classes.filter_map(|id| Some((id.to_string(), self.facts.classes.get(id)?.clone()))).collect(),
            raids: self.facts.raids.get(raid).map(|r| (raid.to_string(), r.clone())).into_iter().collect(),
        }
    }

    /// A class package, only from skills the caller confirms as unlocked. `unlocked` holds the
    /// engine's source keys.
    /// The abilities of a finished team's MC and front row that the evidence of `timing` covers.
    /// `front` has the position, ID, name and level of each character.
    pub(super) fn abilities(&self, class: &str, skills: &[String], front: &[(usize, String, String, Option<Setting<u32>>)]) -> Vec<super::needs::Has> {
        use evaluation::{Source, SourceKind};
        let Some(timing) = &self.timing else { return vec![] };
        let base = |s: &Skill| super::needs::Base { hits: s.hits, debuffs: s.debuffs.iter().cloned().collect(), dispel: s.dispel };
        let mut list = Vec::new();
        if let Some(found) = self.facts.classes.get(class) {
            for s in found.own.iter().chain(skills.iter().filter_map(|name| found.options.get(name))) {
                let source = Source { kind: SourceKind::Class, position: None, id: class.into(), name: found.name.clone(), ability: Some(s.name.clone()) };
                list.push(super::needs::Has { key: s.source.clone(), source, level: None, unlocked: true, assumed: true, base: Some(base(s)) });
            }
        }
        for (position, id, name, level) in front {
            let own = format!("{id}:skill:");
            for key in timing.skills().filter(|k| k.starts_with(&own)) {
                let Some((ability, unlock)) = self.timed.get(key) else { continue };
                let proven = match unlock {
                    Ability::From(n) if level.is_none_or(|l| *n > l.value) => continue,
                    Ability::From(_) => true,
                    Ability::Not(_) => false,
                };
                list.push(super::needs::Has {
                    key: key.clone(), level: level.map(|l| (l.value, matches!(l.basis, Basis::Confirmed))), unlocked: proven, assumed: proven,
                    base: self.facts.actors.get(id).and_then(|a| a.skills.iter().find(|s| s.source == *key)).map(base),
                    source: Source { kind: SourceKind::Character, position: Some(*position), id: id.clone(), name: name.clone(), ability: Some(ability.clone()) },
                });
            }
        }
        list
    }

    pub fn job(&self, class: &str, skills: &[String], unlocked: &BTreeSet<String>) -> std::result::Result<Job, Vec<JobGap>> {
        let Some(found) = self.facts.classes.get(class) else { return Err(vec![JobGap::UnknownClass]) };
        let mut why = Vec::new();
        if found.own.is_empty() { why.push(JobGap::NoClassSkills); }
        if skills.len() > 3 { why.push(JobGap::TooManySkills); }
        let mut needed: Vec<_> = found.own.iter().collect();
        for (i, name) in skills.iter().enumerate() {
            if skills[..i].contains(name) { why.push(JobGap::RepeatedSkill(name.clone())); }
            match found.options.get(name) {
                Some(skill) => needed.push(skill),
                None => why.push(JobGap::NotAnOption(name.clone())),
            }
        }
        why.extend(needed.into_iter().filter(|s| !unlocked.contains(&s.source))
            .map(|s| JobGap::UnlockNotConfirmed(s.source.clone())));
        if why.is_empty() { Ok(Job { id: class.into(), skills: skills.to_vec() }) } else { Err(why) }
    }

    /// The HP that goes with a profile's ATK. `None` if the source has none.
    pub(super) fn hp(&self, kind: Kind, id: &str, p: &Profile) -> Option<f64> {
        match self.staged.get(id).filter(|_| kind == Kind::Summon) {
            Some(s) => s.stats(p.uncap.value, p.level?.value).map(|v| v.1),
            None if self.below_top(kind, id, p.uncap.value) => self.lower_hp.get(&(id.to_string(), p.uncap.value)).copied(),
            None => self.hp.get(&(kind, id.to_string())).copied(),
        }
    }

    /// Whether this item counts with the values of a lower uncap.
    pub(super) fn below_top(&self, kind: Kind, id: &str, uncap: u32) -> bool {
        match kind {
            Kind::Weapon if self.opus.contains_key(id) => self.opus[id].has_below_top(uncap),
            Kind::Weapon => self.arms.get(id).and_then(|a| a.as_ref().ok()).is_some_and(|a| a.lower.contains_key(&uncap)),
            Kind::Summon => !self.staged.contains_key(id) && self.stones.get(id).and_then(|s| s.as_ref().ok()).is_some_and(|s| s.lower.contains_key(&uncap)),
            Kind::Character => false,
        }
    }

    /// The skills of a reviewed Grand weapon, one entry per effect.
    pub(super) fn grand_skills(&self, id: &str, skill_level: u32) -> Option<Vec<(&str, Bonus)>> {
        self.arms.get(id)?.as_ref().ok()?.grand.as_ref()?.bonuses(skill_level)
    }

    /// Whether the skills of this weapon can be stated.
    pub fn selectable(&self, weapon: &str) -> bool {
        self.swords.contains_key(weapon) || self.opus.contains_key(weapon) || self.anklets.contains_key(weapon)
    }

    /// What keeps a sword from being used even once its skills are stated. `None` if stating them
    /// is all that is missing. Which skill levels have values depends on the skills, so it's left out.
    pub(super) fn beyond_skills(&self, c: &Candidate, obtainable: bool) -> Option<State> {
        let any = match self.opus.get(&c.item_id) { Some(o) => o.any_skills(), None => self.swords.get(&c.item_id)?.0.any_skills() };
        match self.state(c, Some(&any)) {
            State::Resolved { potential: Some(_), .. } if obtainable => None,
            State::Resolved { uid, current: Err(mut gaps), potential } => {
                gaps.retain(|g| !matches!(g, Gap::NoValuesAtSkillLevel(_)));
                (!gaps.is_empty()).then_some(State::Resolved { uid, current: Err(gaps), potential })
            }
            State::Resolved { .. } => None,
            other => Some(other),
        }
    }

    /// A stated sword in a state that resolved.
    pub(super) fn configured(&self, weapon: &str, skills: &Skills, skill_level: u32) -> Option<progression::Configured> {
        self.swords.get(weapon)?.0.at(skills, skill_level)
    }

    pub fn resolve(&self, resolution: Resolution) -> Result<Assets> {
        self.resolve_with(resolution, &BTreeMap::new())
    }

    /// `stated` has the skills the player chose, by copy.
    pub fn resolve_with(&self, resolution: Resolution, stated: &BTreeMap<u32, Skills>) -> Result<Assets> {
        if resolution.catalog_built_at != self.facts.built_at {
            return Err("The Inventory was resolved against another game pack.".into());
        }
        Ok(Assets {
            assumed: BTreeMap::new(),
            policy: POLICY,
            inventory_revision: resolution.revision,
            catalog_built_at: resolution.catalog_built_at,
            facts_version: self.facts.version,
            assets: resolution.candidates.into_iter().map(|candidate| Asset {
                state: self.state(&candidate, u32::try_from(candidate.uid).ok().and_then(|uid| stated.get(&uid)).filter(|_| candidate.kind == Kind::Weapon)),
                candidate,
            }).collect(),
        })
    }

    /// [`Rules::resolve_with`], where missing skills don't keep a weapon out: it counts with supported ones, marked as assumed.
    pub(super) fn resolve_open(&self, resolution: Resolution, stated: &BTreeMap<u32, Skills>) -> Result<Assets> {
        let mut assets = self.resolve_with(resolution, stated)?;
        for a in assets.assets.iter_mut().filter(|a| a.candidate.kind == Kind::Weapon) {
            let c = &a.candidate;
            let Ok(uid) = u32::try_from(c.uid) else { continue };
            let open = match &a.state {
                State::Withheld => self.skills_missing(c),
                State::Unsupported(why) => matches!(&why[..], [Unsupported::StatedSkills(gaps)] if gaps.iter().all(|g| matches!(g, SkillGap::NotStated(_)))),
                _ => false,
            };
            if !open { continue; }
            let known = stated.get(&uid).cloned().unwrap_or_default();
            let options = match (self.opus.get(&c.item_id), self.swords.get(&c.item_id)) {
                (Some(o), _) => {
                    let stars = match number(c.observations.uncap) { Observation::Confirmed(n) => n, _ => HIGHEST_STAGE as u32 };
                    let transcended = matches!(c.observations.transcendence, Observation::Confirmed(t) if t != Transcendence::None);
                    o.assumable(stars, &known, transcended)
                }
                (_, Some((sword, _))) => sword.assumable(&known),
                _ => continue,
            };
            let Some(first) = options.first() else { continue };
            a.state = self.assumed_state(c, first);
            assets.assumed.insert(uid, options);
        }
        Ok(assets)
    }

    /// The state of a copy with skills that nobody stated.
    pub(super) fn assumed_state(&self, c: &Candidate, skills: &Skills) -> State {
        let mut state = self.state(c, Some(skills));
        if let State::Resolved { current, potential, .. } = &mut state {
            for p in current.iter_mut().chain(potential) { p.limits.push(Limit::SkillsAssumed); }
        }
        state
    }

    /// What a copy's selectable skills are and how SIERO knows, for the slots open at these stars.
    pub(super) fn skills_used(&self, id: &str, stars: u32, used: &Skills, stated: Option<&Skills>) -> Vec<WeaponSkill> {
        let slots: BTreeSet<u32> = if let Some(o) = self.opus.get(id) { (2..=3).filter(|s| o.opens(*s).is_some_and(|n| n <= stars)).collect() }
            else if self.swords.contains_key(id) { used.keys().copied().collect() }
            else if self.anklets.contains_key(id) { [ANKLET_SLOT].into() } else { return vec![] };
        slots.into_iter().map(|slot| {
            let own = stated.and_then(|s| s.get(&slot));
            let key = own.or(used.get(&slot).filter(|k| *k != weapon_stages::NO_KEY));
            let disputed = own.is_some_and(|k| self.swords.get(id).is_some_and(|s| s.0.disputed(slot, k)));
            WeaponSkill {
                slot, key: key.cloned(),
                name: key.and_then(|k| self.swords.get(id).and_then(|s| s.0.skill_name(slot, k)).map(String::from)
                    .or_else(|| self.choices(id).iter().find(|c| c.slot == i64::from(slot) && c.key == *k).map(|c| c.name.clone()))),
                basis: match (own, key) { (Some(_), _) if !disputed => SkillBasis::Confirmed, (None, Some(_)) => SkillBasis::Assumed, _ => SkillBasis::LeftOut },
            }
        }).collect()
    }

    /// Whether the player only has to state this copy's skills. A transcendence doesn't stand in the way of a Dark Opus.
    pub(super) fn skills_missing(&self, c: &Candidate) -> bool {
        matches!(&c.disposition, Disposition::Withheld(why) if why.iter().any(|b| matches!(b, Blocker::UnresolvedWeaponOptions(_)))
            && why.iter().all(|b| matches!(b, Blocker::UnresolvedWeaponOptions(_)) || (*b == Blocker::IncompleteTranscendence && self.opus.contains_key(&c.item_id))))
    }

    fn state(&self, c: &Candidate, skills: Option<&Skills>) -> State {
        let Some((below, had)) = before_transcendence(c, self.opus.contains_key(&c.item_id)) else {
            // Some skills say that the copy is transcended.
            let transcended = skills.and_then(|s| s.get(&3)).is_some_and(|key| weapon_stages::TRANSCENDED_OPUS.contains(&key.as_str()));
            if transcended && self.opus.contains_key(&c.item_id) && c.observations.transcendence == Observation::Confirmed(Transcendence::None) {
                return State::Unsupported(vec![Unsupported::StatedSkills(vec![SkillGap::Unknown(3)])]);
            }
            return self.state_of(c, skills);
        };
        let mut state = self.state_of(&below, skills);
        if let State::Resolved { current, potential, .. } = &mut state {
            for p in current.iter_mut().chain(potential) {
                if let (Some(level), Some(from)) = (&mut p.level, had) { level.basis = Basis::Lowered { from }; }
                if let (Some(skill), Some(Observation::Confirmed(from))) = (&mut p.skill_level, skill(c.observations.skill_level)) {
                    if from > skill.value { skill.basis = Basis::Lowered { from }; }
                }
                for limit in p.limits.iter_mut().filter(|l| **l == Limit::TranscendenceNotSupported) { *limit = Limit::TranscendenceLeftOut; }
            }
        }
        state
    }

    fn state_of(&self, c: &Candidate, skills: Option<&Skills>) -> State {
        let opus = self.opus.get(&c.item_id);
        let stars = match number(c.observations.uncap) { Observation::Confirmed(n) => n, _ => HIGHEST_STAGE as u32 };
        // Below 4 stars there is nothing to choose yet.
        let none = Skills::new();
        let powers = self.anklets.get(&c.item_id);
        let skills = skills.filter(|_| self.selectable(&c.item_id)).or(opus.filter(|_| stars == 3).map(|_| &none));
        let uid = match &c.disposition {
            Disposition::PendingRules { uid } => Some(*uid),
            // The stated skills are the evidence that was missing.
            Disposition::Withheld(why) if (skills.is_some() || powers.is_some()) && matches!(why.as_slice(), [Blocker::UnresolvedWeaponOptions(_)]) => u32::try_from(c.uid).ok(),
            Disposition::Withheld(_) => None,
        };
        let (Some(uid), Some(catalog_max)) = (uid, c.catalog_max_uncap) else { return State::Withheld };
        let staged = self.staged.get(&c.item_id).filter(|_| c.kind == Kind::Summon);
        let missing = vec![Unsupported::MissingFromFacts];
        let unsupported = match c.kind {
            Kind::Character => match self.kits.get(&c.item_id) {
                // The facts hold SSR characters only.
                None => Some(vec![Unsupported::Rarity]),
                Some(kit) if kit.element == Element::Any => Some(vec![Unsupported::Element]),
                Some(_) => None,
            },
            Kind::Weapon if powers.is_some() => {
                let gaps: Vec<_> = skills.into_iter().flatten().filter(|(slot, key)| **slot != ANKLET_SLOT || powers.is_none_or(|p| p.iter().all(|o| o.key != **key)))
                    .map(|(slot, _)| SkillGap::Unknown(*slot)).collect();
                (!gaps.is_empty()).then(|| vec![Unsupported::StatedSkills(gaps)])
            }
            Kind::Weapon if skills.is_some() => skills.map(|s| opus.map_or_else(|| self.swords[&c.item_id].0.gaps(s), |o| o.gaps(stars, s)))
                .filter(|gaps| !gaps.is_empty()).map(|gaps| vec![Unsupported::StatedSkills(gaps)]),
            Kind::Weapon => self.arms.get(&c.item_id).map_or(Some(missing), |a| a.as_ref().err().cloned()),
            Kind::Summon if staged.is_some() => None,
            Kind::Summon => self.stones.get(&c.item_id).map_or(Some(missing), |s| s.as_ref().err().cloned()),
        };
        if let Some(why) = unsupported {
            return State::Unsupported(why);
        }
        let seen = &c.observations;
        // Only weapons get here. No values below a transcendence are known for them.
        if matches!(seen.transcendence, Observation::Confirmed(t) if t != Transcendence::None) {
            return State::Unsupported(vec![Unsupported::Transcended]);
        }
        if let Some(stages) = staged {
            // Nothing is assumed upwards, because no source says which level a star ends at.
            return State::Resolved { uid, current: self.staged(c, stages).map(Box::new), potential: None };
        }
        let top = catalog_max.min(HIGHEST_STAGE) as u32;
        let conflicts = contradictions(c, top);
        if !conflicts.is_empty() {
            return State::Contradictory(conflicts);
        }
        // An unconfirmed transcendence can't be set aside, unless a confirmed lower uncap rules it out.
        let marked = matches!(seen.transcendence, Observation::Unverified(t) if t != Transcendence::None)
            && !matches!(seen.uncap, Observation::Confirmed(n) if n < HIGHEST_STAGE);
        let maybe_beyond = marked || level_beyond(c, top);
        let mut current = self.current(c, top, skills);
        if marked {
            let mut gaps = current.err().unwrap_or_default();
            gaps.push(Gap::Unconfirmed(Field::Transcendence));
            current = Err(gaps);
        }
        // The supported maximum could be a step down from a transcended copy.
        // The skill that comes with the last star may not be stated yet.
        let reachable = opus.zip(skills).is_none_or(|(o, s)| o.gaps(top, s).is_empty());
        let potential = (reachable && (!maybe_beyond || catalog_max <= HIGHEST_STAGE))
            .then(|| self.potential(c, top, skills))
            .flatten()
            .filter(|best| !current.as_ref().is_ok_and(|now| now.same_state(best)));
        State::Resolved { uid, current: current.map(Box::new), potential: potential.map(Box::new) }
    }

    /// A copy with separate values per stage. Its uncap and its level both have to be confirmed.
    fn staged(&self, c: &Candidate, stages: &stages::Stages) -> std::result::Result<Profile, Vec<Gap>> {
        let seen = &c.observations;
        let (uncap, level) = (number(seen.uncap), number(seen.level));
        let mut gaps = Vec::new();
        match uncap {
            Observation::Confirmed(n) if stages.stars().contains(&n) => {}
            Observation::Confirmed(n) => gaps.push(Gap::NoValuesAtUncap(n)),
            Observation::Unverified(_) => gaps.push(Gap::Unconfirmed(Field::Uncap)),
            Observation::Absent => if let Observation::Confirmed(n) = level { gaps.push(Gap::UncapUnknownAtLevel(n)) },
        }
        let stars = match uncap { Observation::Confirmed(n) => n, _ => HIGHEST_STAGE as u32 };
        match level {
            Observation::Confirmed(n) => if gaps.is_empty() && stages.stats(stars, n).is_none() { gaps.push(Gap::NoValuesAtLevel(n)) },
            Observation::Unverified(_) => gaps.push(Gap::Unconfirmed(Field::Level)),
            Observation::Absent => gaps.push(Gap::LevelCapUnknown(stars)),
        }
        if matches!(seen.transcendence, Observation::Unverified(t) if t != Transcendence::None) && stars == HIGHEST_STAGE as u32 {
            gaps.push(Gap::Unconfirmed(Field::Transcendence));
        }
        match (uncap, level) {
            (Observation::Confirmed(stars), Observation::Confirmed(level)) if gaps.is_empty() => {
                let known = |value| Setting { value, basis: Basis::Confirmed };
                Ok(self.profile(c, known(stars), Some(known(level)), None, None))
            }
            _ => Err(gaps),
        }
    }

    /// Whether there are values at an uncap below the highest. A sword's stated skills have none there.
    fn has_lower(&self, c: &Candidate, stars: u32, skills: Option<&Skills>) -> bool {
        (skills.is_none() || self.opus.contains_key(&c.item_id) || self.anklets.contains_key(&c.item_id)) && self.below_top(c.kind, &c.item_id, stars)
    }

    /// What the player confirmed, with assumptions only where nothing was said.
    fn current(&self, c: &Candidate, top: u32, skills: Option<&Skills>) -> std::result::Result<Profile, Vec<Gap>> {
        let mut gaps = Vec::new();
        let seen = &c.observations;
        let uncap = match number(seen.uncap) {
            Observation::Unverified(n) if n != top => { gaps.push(Gap::Unconfirmed(Field::Uncap)); None }
            other => Some(fill(other, top)),
        };
        let stars_confirmed = matches!(seen.uncap, Observation::Confirmed(_));
        if let Some(uncap) = uncap {
            if c.kind != Kind::Character && uncap.value != top && !self.has_lower(c, uncap.value, skills) {
                gaps.push(Gap::NoValuesAtUncap(uncap.value));
            }
        }
        let stars = uncap.map_or(top, |u| u.value);
        let known = stars == top || self.has_lower(c, stars, skills);
        let level = match (number(seen.level), level_cap(c.kind, stars)) {
            (Observation::Confirmed(n), _) if level_beyond(c, top) => { gaps.push(Gap::NoValuesAtLevel(n)); None }
            (Observation::Unverified(_), _) if level_beyond(c, top) => { gaps.push(Gap::Unconfirmed(Field::Level)); None }
            // Nothing says at which level the pack's summon values were taken.
            (Observation::Confirmed(n), _) if c.kind == Kind::Summon => { gaps.push(Gap::NoValuesAtLevel(n)); None }
            (Observation::Unverified(_), _) if c.kind == Kind::Summon => { gaps.push(Gap::Unconfirmed(Field::Level)); None }
            (Observation::Absent, _) if c.kind == Kind::Summon => None,
            (Observation::Confirmed(n), cap) => {
                // A character's mechanics follow the level. A weapon's values exist only at a cap.
                if c.kind == Kind::Weapon && !stars_confirmed && cap != Some(n) { gaps.push(Gap::UncapUnknownAtLevel(n)); }
                else if c.kind == Kind::Weapon && known && cap != Some(n) { gaps.push(Gap::NoValuesAtLevel(n)); }
                Some(Setting { value: n, basis: Basis::Confirmed })
            }
            (Observation::Unverified(n), cap) if cap != Some(n)
                && !(stars_confirmed && level_bound(c.kind, stars).is_some_and(|most| n > most)) => {
                gaps.push(Gap::Unconfirmed(Field::Level));
                None
            }
            (other, Some(cap)) => Some(fill(other, cap)),
            (_, None) => {
                if c.kind == Kind::Character { gaps.push(Gap::LevelCapUnknown(stars)); }
                None
            }
        };
        let opus = self.opus.get(&c.item_id);
        let skill_level = (c.kind == Kind::Weapon).then(|| {
            let cap = engine::skill_level_for_uncap(stars);
            match skill(seen.skill_level) {
                // The reviewed lower values for these families can understate a confirmed level.
                Some(Observation::Confirmed(n)) if n < cap && (opus.is_some_and(|o| o.has(stars)) || self.swords.contains_key(&c.item_id)) => {
                    let value = opus.map_or_else(|| ATMA_ULTIMA_SKILL_LEVELS.into_iter().find(|l| *l <= n), |o| o.skill_level(stars, n)).unwrap_or(n);
                    Some(Setting { value, basis: if value == n { Basis::Confirmed } else { Basis::Lowered { from: n } } })
                }
                Some(Observation::Confirmed(n)) => Some(Setting { value: n, basis: Basis::Confirmed }),
                Some(observation) if known => {
                    let default = self.default_skill_level(&c.item_id, stars, skills);
                    match (observation, default) {
                        (Observation::Absent, Some(n)) => Some(fill(observation, n)),
                        (Observation::Unverified(n), Some(default)) if n == default => Some(fill(observation, n)),
                        (Observation::Unverified(_), _) => { gaps.push(Gap::Unconfirmed(Field::SkillLevel)); None }
                        _ => { gaps.push(Gap::NoValuesAtSkillLevel(cap)); None }
                    }
                }
                Some(_) => None,
                None => { gaps.push(Gap::Unconfirmed(Field::SkillLevel)); None }
            }
        }).flatten();
        if let (Some(s), Kind::Weapon) = (skill_level, c.kind) {
            if known && self.weapon(&c.item_id, stars, s.value, skills).is_none() { gaps.push(Gap::NoValuesAtSkillLevel(s.value)); }
        }
        let Some(uncap) = uncap.filter(|_| gaps.is_empty()) else { return Err(gaps) };
        Ok(self.profile(c, uncap, level, skill_level, skills))
    }

    /// The highest supported state, saying which confirmed values it would raise.
    fn potential(&self, c: &Candidate, top: u32, skills: Option<&Skills>) -> Option<Profile> {
        let seen = &c.observations;
        let skill_level = if c.kind == Kind::Weapon {
            let default = self.default_skill_level(&c.item_id, top, skills)?;
            let observed = skill(seen.skill_level).unwrap_or(Observation::Absent);
            if matches!(observed, Observation::Confirmed(n) if n > default) {
                return None;
            }
            Some(raise(observed, default))
        } else {
            None
        };
        let level = level_cap(c.kind, top).map(|cap| raise(number(seen.level), cap));
        Some(self.profile(c, raise(number(seen.uncap), top), level, skill_level, skills))
    }

    /// An evaluable default for the resolved stage and configuration. The uncap ceiling
    /// bounds the search. It does not establish that this copy has values at that level.
    fn default_skill_level(&self, id: &str, stars: u32, skills: Option<&Skills>) -> Option<u32> {
        let cap = engine::skill_level_for_uncap(stars);
        if let (Some(opus), Some(skills)) = (self.opus.get(id), skills) {
            return opus.skill_levels(stars, cap).find(|&level| opus.at(stars, skills, level).is_some());
        }
        if let (Some((sword, _)), Some(skills)) = (self.swords.get(id), skills) {
            return ATMA_ULTIMA_SKILL_LEVELS.into_iter()
                .find(|&level| level <= cap && sword.at(skills, level).is_some());
        }
        let Ok(arm) = self.arms.get(id)? else { return None };
        let reviewed = arm.lower.get(&stars).unwrap_or(&arm.item).skill_level;
        (reviewed <= cap).then_some(reviewed)
    }

    /// Only for a state whose values are known to exist.
    fn profile(&self, c: &Candidate, uncap: Setting<u32>, level: Option<Setting<u32>>, skill_level: Option<Setting<u32>>,
               skills: Option<&Skills>) -> Profile {
        let mechanics = match c.kind {
            Kind::Character => {
                let reached = level.map_or(0, |l| l.value);
                let (mut abilities, mut withheld) = (Vec::new(), Vec::new());
                for (source, ability) in &self.kits[&c.item_id].abilities {
                    match *ability {
                        Ability::From(n) if n <= reached => abilities.push(source.clone()),
                        Ability::From(n) => withheld.push((source.clone(), AbilityGap::Locked(n))),
                        Ability::Not(gap) => withheld.push((source.clone(), gap)),
                    }
                }
                Mechanics::Character { abilities, withheld }
            }
            Kind::Weapon => Mechanics::Weapon(skill_level.and_then(|s| self.weapon(&c.item_id, uncap.value, s.value, skills))
                .expect("the caller checked this skill level")),
            Kind::Summon => match (self.staged.get(&c.item_id), &self.stones[&c.item_id]) {
                (Some(s), _) => {
                    let level = level.expect("the caller checked this level").value;
                    Mechanics::Summon {
                        atk: s.stats(uncap.value, level).expect("the caller checked these values").0,
                        main: s.aura(uncap.value).expect("the caller checked this uncap"),
                        // Whether there is one below a transcendence isn't published.
                        sub: Aura { text: AuraText::NotListed, effects: vec![], withheld: vec![], wings: None, trance: None },
                    }
                }
                (None, Ok(s)) if uncap.value != s.top => {
                    let (atk, main, sub) = s.lower.get(&uncap.value).expect("the caller checked this uncap").clone();
                    Mechanics::Summon { atk, main, sub }
                }
                (None, Ok(s)) => Mechanics::Summon { atk: s.atk, main: s.main.clone(), sub: s.sub.clone() },
                (None, Err(_)) => unreachable!("unsupported summons have no profile"),
            },
        };
        let seen = &c.observations;
        let beyond = c.catalog_max_uncap.is_some_and(|n| n > HIGHEST_STAGE);
        let limits = [
            (beyond, Limit::TranscendenceNotSupported),
            (beyond && uncap.value == HIGHEST_STAGE as u32 && !matches!(seen.transcendence, Observation::Confirmed(_))
                && !matches!(uncap.basis, Basis::Upgrade { .. }), Limit::TranscendenceUnknown),
            (c.kind == Kind::Summon && level.is_none(), Limit::LevelNotStated),
            (self.anklets.contains_key(&c.item_id) && (uncap.value != HIGHEST_STAGE as u32 || skills.is_none_or(|s| s.is_empty())), Limit::AnkletSkillLeftOut),
            (c.kind == Kind::Weapon && skills.into_iter().flatten().any(|(slot, key)| self.swords.get(&c.item_id).is_some_and(|s| s.0.disputed(*slot, key)))
                || c.kind == Kind::Weapon && self.left_out.contains(&evaluation::Index::weapon_key(&c.item_id, Some(uncap.value).filter(|n| self.below_top(c.kind, &c.item_id, *n)))), Limit::SkillLeftOut),
            (!matches!(seen.plus, Observation::Absent | Observation::Confirmed(0)), Limit::PlusMarksNotModelled),
            (seen.has_unverified_awakening, Limit::AwakeningNotModelled),
            (seen.has_unverified_extras, Limit::ExtrasNotModelled),
        ].into_iter().filter_map(|(found, limit)| found.then_some(limit)).collect();
        Profile { uncap, level, skill_level, mechanics, limits }
    }

    /// The reviewed weapon at the highest level of this uncap, with this skill level.
    fn weapon(&self, id: &str, uncap: u32, skill_level: u32, skills: Option<&Skills>) -> Option<GridWeapon> {
        if let (Some(opus), Some(skills)) = (self.opus.get(id), skills) { return opus.at(uncap, skills, skill_level); }
        if let (Some((sword, item)), Some(skills)) = (self.swords.get(id), skills) {
            sword.at(skills, skill_level)?;
            let mut item = GridWeapon { skill_level, ..item.clone() };
            if let Some((slot, option)) = sword.amplifies(skills) {
                item.bonuses = option.bonuses.clone();
                (item.key_slots, item.chosen) = (vec![(slot, vec![option])], vec![0]);
            }
            return Some(item);
        }
        let Ok(arm) = self.arms.get(id)? else { return None };
        // The reviewed values and the points by skill level belong to the highest uncap.
        if let Some(item) = arm.lower.get(&uncap) { return (item.skill_level == skill_level).then(|| item.clone()); }
        let mut item = arm.item.clone();
        if let (Some(grand), true) = (&arm.grand, skill_level != item.skill_level) {
            item.bonuses = grand.bonuses(skill_level)?.into_iter().map(|(_, b)| b).collect();
            in_order(&mut item);
            item.fixed = item.bonuses.clone();
            item.skill_level = skill_level;
        } else if skill_level != item.skill_level {
            let at = |level| arm.curve.iter().find(|(l, _)| *l == level).map(|(_, v)| *v);
            let effect = engine::only_gain(&mut item.bonuses)?;
            // The curve must be the one behind the reviewed value.
            if effect.formula.is_some() || at(item.skill_level) != Some(effect.value) { return None; }
            effect.value = at(skill_level)?;
            item.fixed = item.bonuses.clone();
            item.skill_level = skill_level;
        }
        let power = self.anklets.get(id).zip(skills).and_then(|(powers, s)| powers.iter().find(|o| s.get(&ANKLET_SLOT) == Some(&o.key)));
        if let Some(power) = power {
            item.bonuses.extend(power.bonuses.iter().cloned());
            (item.key_slots, item.chosen) = (vec![(ANKLET_SLOT, vec![power.clone()])], vec![0]);
        }
        Some(item)
    }
}

/// A transcended character, summon or Dark Opus as it was before, and the level it has now if that is
/// higher.
///
/// The transcended state isn't reviewed. The one before it understates the copy and never overstates
/// it: transcendence only adds to the abilities SIERO reads, to a summon's ATK, HP and main aura, and
/// to the ATK, HP and skills of an Opus.
fn before_transcendence(c: &Candidate, opus: bool) -> Option<(Candidate, Option<u32>)> {
    let options = |b: &Blocker| opus && matches!(b, Blocker::UnresolvedWeaponOptions(_));
    let known = match &c.disposition {
        Disposition::PendingRules { .. } => true,
        Disposition::Withheld(why) => why.iter().all(|b| *b == Blocker::IncompleteTranscendence || options(b)),
    };
    let cap = match c.kind { Kind::Character => 100, Kind::Summon => 200, Kind::Weapon if opus => 200, Kind::Weapon => return None };
    if !known || !matches!(c.observations.transcendence, Observation::Confirmed(t) if t != Transcendence::None) { return None; }
    let mut below = c.clone();
    below.observations.transcendence = Observation::Confirmed(Transcendence::None);
    below.disposition = match &c.disposition {
        // Its skills still have to be stated.
        Disposition::Withheld(why) if why.iter().any(options) => Disposition::Withheld(why.iter().filter(|b| options(b)).cloned().collect()),
        _ => Disposition::PendingRules { uid: u32::try_from(c.uid).ok()? },
    };
    if c.kind == Kind::Weapon {
        let most = engine::skill_level_for_uncap(HIGHEST_STAGE as u32);
        match skill(c.observations.skill_level) {
            Some(Observation::Confirmed(n)) if n > most => below.observations.skill_level = Observation::Confirmed(SkillLevel::Level(most.into())),
            Some(Observation::Unverified(n)) if n > most => below.observations.skill_level = Observation::Absent,
            _ => {}
        }
    }
    let mut had = None;
    match number(c.observations.level) {
        Observation::Confirmed(n) if n > cap => {
            below.observations.level = Observation::Confirmed(cap.into());
            had = Some(n);
        }
        // An old level, from before or after the transcendence, says nothing about the state used here.
        Observation::Unverified(n) if n > cap || c.kind == Kind::Character => below.observations.level = Observation::Absent,
        _ => {}
    }
    Some((below, had))
}

/// Documented percent values by skill level. No interpolation.
fn points(json: &str) -> Option<Vec<(u32, f64)>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let (levels, values) = (v["levels"].as_array()?, v["values"].as_array()?);
    (v["unit"] == "%" && levels.len() == values.len()).then(|| levels.iter().zip(values)
        .filter_map(|(l, x)| Some((l.as_u64()? as u32, x.as_f64()?))).collect())
}

/// A level that only a transcended copy reaches, where nothing confirmed rules that out.
fn level_beyond(c: &Candidate, top: u32) -> bool {
    let seen = &c.observations;
    let level = match number(seen.level) {
        Observation::Confirmed(n) | Observation::Unverified(n) => n,
        Observation::Absent => return false,
    };
    c.catalog_max_uncap.is_some_and(|n| n > HIGHEST_STAGE)
        && !matches!(seen.uncap, Observation::Confirmed(n) if n < HIGHEST_STAGE)
        && !matches!(seen.transcendence, Observation::Confirmed(_))
        && level_bound(c.kind, top).is_some_and(|most| level > most)
}

/// Confirmed values that exclude each other. An unverified value never refutes a confirmed one.
fn contradictions(c: &Candidate, top: u32) -> Vec<Field> {
    let stars = match number(c.observations.uncap) { Observation::Confirmed(n) => n, _ => top };
    let level = matches!(number(c.observations.level), Observation::Confirmed(n)
        if n == 0 || (!level_beyond(c, top) && level_bound(c.kind, stars).is_some_and(|most| n > most)));
    let skill_level = matches!(skill(c.observations.skill_level), Some(Observation::Confirmed(n))
        if n == 0 || n > engine::skill_level_for_uncap(stars));
    [(level, Field::Level), (skill_level, Field::SkillLevel)].into_iter().filter_map(|(bad, f)| bad.then_some(f)).collect()
}

fn map<T, U>(seen: Observation<T>, f: impl Fn(T) -> U) -> Observation<U> {
    match seen {
        Observation::Absent => Observation::Absent,
        Observation::Unverified(v) => Observation::Unverified(f(v)),
        Observation::Confirmed(v) => Observation::Confirmed(f(v)),
    }
}

/// C1 keeps these between 0 and 999. Anything else saturates and so never matches a cap.
fn number(seen: Observation<i64>) -> Observation<u32> {
    map(seen, |n| u32::try_from(n).unwrap_or(if n < 0 { 0 } else { u32::MAX }))
}

/// Missing for SP, which is not a number.
fn skill(seen: Observation<SkillLevel>) -> Option<Observation<u32>> {
    match seen {
        Observation::Absent => Some(Observation::Absent),
        Observation::Unverified(SkillLevel::Level(n)) => Some(number(Observation::Unverified(n))),
        Observation::Confirmed(SkillLevel::Level(n)) => Some(number(Observation::Confirmed(n))),
        Observation::Unverified(SkillLevel::Sp) | Observation::Confirmed(SkillLevel::Sp) => None,
    }
}

/// The confirmed value, or the assumed one.
fn fill(seen: Observation<u32>, assumed: u32) -> Setting<u32> {
    match seen {
        Observation::Confirmed(value) => Setting { value, basis: Basis::Confirmed },
        Observation::Unverified(v) => Setting { value: assumed, basis: Basis::Assumed { unverified: Some(v) } },
        Observation::Absent => Setting { value: assumed, basis: Basis::Assumed { unverified: None } },
    }
}

/// The highest value, keeping what was confirmed below it.
fn raise(seen: Observation<u32>, best: u32) -> Setting<u32> {
    match fill(seen, best) {
        Setting { value: from, basis: Basis::Confirmed } if from != best => Setting { value: best, basis: Basis::Upgrade { from } },
        same => same,
    }
}
