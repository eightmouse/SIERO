//! Grand weapons and Atma and Ultima weapons at their highest supported stage.
//!
//! The pack misses the second effect of several Grand skills and the HP of every sword skill.
//! `data/weapon_stages.json` has the reviewed values. `pipeline/tools/weapon_stages.py` writes it
//! from the D2.2 evidence and one page of the wiki, whose digests it carries.
use super::*;

const PAGE: &str = "be96805991b72be7be62fa08a9642312d3dd1a922789d72ce6d17b59b5818a0d";
const EVIDENCE: &str = "cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f";

/// Stands for a slot nobody used a Gauph Key, pendulum, chain or teluma on.
pub(super) const NO_KEY: &str = "none";

/// The skills a player chose for a copy, by slot, as the catalog's keys.
pub type Skills = BTreeMap<u32, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    evidence_sha256: String,
    page_sha256: String,
    grand: BTreeMap<String, Grand>,
    swords: BTreeMap<String, Kind>,
}

/// Percent values as (skill level, value), for exact levels only.
type Points = Vec<(u32, f64)>;

fn at(points: &Points, skill_level: u32) -> Option<f64> {
    points.iter().find(|p| p.0 == skill_level).map(|p| p.1)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grand {
    #[allow(dead_code)]
    name: String,
    pub element: Element,
    skills: Vec<Skill>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Skill {
    name: String,
    #[allow(dead_code)]
    unlock: u32,
    effects: BTreeMap<String, Points>,
}

impl Grand {
    /// The stars of the reviewed state, at level 150.
    pub const STARS: u32 = 4;

    /// Each skill's name with one of its effects, for a team of the weapon's own element.
    pub fn bonuses(&self, skill_level: u32) -> Option<Vec<(&str, Bonus)>> {
        self.skills.iter().flat_map(|s| s.effects.iter().map(move |(stat, points)| Some((s.name.as_str(), bonus(stat, "normal", at(points, skill_level)?))))).collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kind {
    stars: u32,
    types: BTreeMap<String, OfType>,
    slots: BTreeMap<u32, BTreeMap<String, Choice>>,
}

/// What differs between the weapon types: the names of the first skill, and who it is for.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfType {
    names: BTreeMap<String, String>,
    weapons: BTreeMap<String, Element>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    #[serde(default)]
    name: String,
    /// Missing when a value isn't published.
    effects: Option<BTreeMap<String, Value>>,
}

/// `None` where the sources disagree.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Value {
    ByLevel(Points),
    Fixed(f64),
    Disputed(()),
}

/// An Atma or Ultima weapon, whose skills the player chooses. Only one of these fits in a grid.
#[derive(Debug, Clone)]
pub(super) struct Sword {
    pub element: Element,
    pub stars: u32,
    slots: BTreeMap<u32, BTreeMap<String, Choice>>,
}

/// Why the stated skills don't describe the weapon at its highest stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillGap {
    /// Nobody stated the skill of this slot.
    NotStated(u32),
    /// The catalog lists no such skill for this slot.
    Unknown(u32),
    /// A value of the stated skill is missing or disputed in the sources.
    NoValues(u32),
}

impl Sword {
    /// The skill a slot has without a Gauph Key, which the catalog doesn't list as an option.
    pub fn without_key(&self) -> impl Iterator<Item = (u32, &str)> {
        self.slots.iter().filter_map(|(slot, keys)| Some((*slot, keys.get(NO_KEY)?.name.as_str())))
    }

    /// Any skills with published values. It only stands for "the skills are stated".
    pub fn any_skills(&self) -> Skills {
        self.slots.keys().filter_map(|slot| {
            let key = self.slots[slot].keys().find(|key| !self.gaps(&Skills::from([(*slot, key.to_string())])).contains(&SkillGap::NoValues(*slot)))?;
            Some((*slot, key.clone()))
        }).collect()
    }

    pub fn gaps(&self, skills: &Skills) -> Vec<SkillGap> {
        let slots: BTreeSet<_> = self.slots.keys().chain(skills.keys()).copied().collect();
        slots.into_iter().filter_map(|slot| {
            let Some(key) = skills.get(&slot) else { return Some(SkillGap::NotStated(slot)) };
            let Some(found) = self.slots.get(&slot).and_then(|s| s.get(key)) else { return Some(SkillGap::Unknown(slot)) };
            found.effects.is_none().then_some(SkillGap::NoValues(slot))
        }).collect()
    }

    pub fn skill_name(&self, slot: u32, key: &str) -> Option<&str> { Some(self.slots.get(&slot)?.get(key)?.name.as_str()) }

    /// Whether the sources disagree on what this skill adds. It is left out, and the rest of the weapon counts.
    pub fn disputed(&self, slot: u32, key: &str) -> bool {
        self.slots.get(&slot).and_then(|s| s.get(key)?.effects.as_ref()).is_some_and(|e| e.values().any(|v| matches!(v, Value::Disputed(()))))
    }

    /// Every way to fill the slots nobody stated, with skills that change what the engine ranks.
    pub fn assumable(&self, stated: &Skills) -> Vec<Skills> {
        assumable(&self.gaps(stated), stated, |slot| {
            // Dominion has the most ATK, and what else the others have isn't ranked. Nor is any second skill.
            let keys: &[&str] = match slot { 1 => &["a1"], 3 => &["a3"], _ => &[] };
            keys.iter().copied().filter(|k| self.slots.get(&slot).is_some_and(|s| s.contains_key(*k)) && !self.disputed(slot, k)).collect()
        })
    }

    /// The stated skill that amplifies damage joins the grid, where only the strongest of its kind counts.
    pub fn amplifies(&self, skills: &Skills) -> Option<(u32, engine::KeyOption)> {
        skills.iter().find_map(|(slot, key)| {
            let skill = self.slots.get(slot)?.get(key)?;
            let Value::Fixed(v) = skill.effects.as_ref()?.get("damage_amp")? else { return None };
            Some((*slot, engine::KeyOption { key: key.clone(), name: skill.name.clone(), bonuses: vec![amplify(*v)] }))
        })
    }

    /// The stated skills at a skill level, if every value is published there.
    pub fn at(&self, skills: &Skills, skill_level: u32) -> Option<progression::Configured> {
        if !self.gaps(skills).is_empty() { return None; }
        let (mut names, mut effects) = (Vec::new(), Vec::new());
        for (slot, key) in skills {
            let skill = &self.slots[slot][key];
            for (stat, value) in skill.effects.as_ref()?.iter().filter(|(stat, v)| *stat != "damage_amp" && !matches!(v, Value::Disputed(()))) {
                effects.push((skill.name.clone(), stat.clone(), match value {
                    Value::ByLevel(points) => at(points, skill_level)?,
                    Value::Fixed(v) => *v,
                    Value::Disputed(()) => return None,
                }));
            }
            names.push(skill.name.clone());
        }
        Some(progression::Configured::stated(names, effects))
    }
}

/// Every combination of `keys` for the slots that aren't stated. None if something else is wrong with the statement.
/// A slot without such a key stays open, which `NO_KEY` stands for: whatever is in it only adds something.
fn assumable<'a>(gaps: &[SkillGap], stated: &Skills, keys: impl Fn(u32) -> Vec<&'a str>) -> Vec<Skills> {
    let mut all = vec![stated.clone()];
    for gap in gaps {
        let SkillGap::NotStated(slot) = gap else { return vec![] };
        let mut keys = keys(*slot);
        if keys.is_empty() { keys.push(NO_KEY); }
        all = all.into_iter().flat_map(|s| keys.iter().map(move |k| { let mut s = s.clone(); s.insert(*slot, k.to_string()); s }).collect::<Vec<_>>()).collect();
    }
    if gaps.is_empty() { vec![] } else { all }
}

/// Dark Opus weapons, below their transcendence. The player chooses the second skill from 4 stars on
/// and the third from 5 on. Only one of these fits in a grid.
#[derive(Debug, Clone)]
pub(super) struct Opus {
    pub element: Element,
    /// By stars and skill level, from the pack. The options are still open.
    stages: BTreeMap<(u32, u32), GridWeapon>,
    /// The highest stars of the weapon, if a stage is for those.
    top: Option<u32>,
    draconic: bool,
}

/// Draconic and Draconic Provenance weapons work like a Dark Opus: the player chooses the second and third skill.
pub(super) const DRACONIC: [&str; 2] = ["draconic", "draconicprovenance"];
const DRACONIC_OPTIONS: [(u32, &[&str]); 2] = [(2, &["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9"]), (3, &["a1", "a2"])];

/// The first skill of a Draconic weapon as a battle starts. It gives 0.1% EX ATK per turn and skill level, up to 25%, and
/// the first turn counts. That turn is all that is certain, so the rest isn't counted.
///
/// This and the second skills are from the `draconic` section of the values with the digest
/// 287f3cf19dea053e184ecaa090724248155a212282981dc5f948ead0740dc566.
pub(super) fn draconic(skill_level: u32) -> Bonus {
    Bonus { condition: Some("first_turn".into()), ..bonus("atk", "ex", f64::from(skill_level) / 10.) }
}

/// The second skill of a Draconic weapon. None of them changes damage dealt to a foe that has an element.
fn draconic_extra(slot: u32, key: &str, skill_level: u32) -> Vec<(&'static str, f64)> {
    // The page's own table has 25% at skill level 15, where step 4 had one number for all levels.
    let reduction = if skill_level == 20 { 30. } else { 25. };
    match (slot, key, skill_level) {
        (2, "a1", 10 | 15 | 20) => vec![("def", skill_level.into())],
        (2, "a2", 15 | 20) => vec![("fire_damage_reduction", reduction)],
        (2, "a3", 15 | 20) => vec![("water_damage_reduction", reduction)],
        (2, "a4", 15 | 20) => vec![("earth_damage_reduction", reduction)],
        (2, "a5", 15 | 20) => vec![("wind_damage_reduction", reduction)],
        (2, "a6", 15 | 20) => vec![("light_damage_reduction", reduction)],
        (2, "a7", 15 | 20) => vec![("dark_damage_reduction", reduction)],
        (2, "a8", _) => vec![("added_hp", 10_000.)],
        (2, "a9", _) => vec![("non_elemental_foe_amp", 10.)],
        _ => vec![],
    }
}

/// The options the engine can work with, by slot. What it can't count of one is listed with the reason, and a cost keeps
/// its skill from counting.
const OPUS_OPTIONS: [(u32, &[&str]); 2] = [(2, &["a1", "a2", "a3", "a4"]), (3, &["a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "a10", "a11", "a12", "a13", "a14"])];

/// The third skills that only a transcended Dark Opus can have.
pub(super) const TRANSCENDED_OPUS: [&str; 3] = ["a12", "a13", "a14"];

/// Temptation, Progression, Forbidden Fruit and Wicked Conduct, of which the pack has no values: "tbe_gaps.json" of Data Engineering,
/// digest e260d03b86a4d30f05833834626473f4dfcc3e0c7c0bed9dcbe1501cdfbdfca2, and the catalog's own texts.
fn opus_unread(key: &str, skill_level: u32) -> Vec<Bonus> {
    let limited = |stat: &str, group: &str, value: f64, limit: &str| Bonus { condition: Some(limit.into()), ..bonus(stat, group, value) };
    let turns = "battle:based on turns passed";
    match (key, skill_level) {
        ("a4", 15) => vec![limited("atk", "elemental", 1.2, turns)],
        ("a4", 20) => vec![limited("atk", "elemental", 1.5, turns)],
        // The buffs last four turns, and the cut to max HP stays.
        ("a8", _) => [("atk", "normal", 50.), ("damage_cap", "other", 10.), ("double_attack_rate", "other", 35.), ("triple_attack_rate", "other", 25.)]
            .map(|(stat, group, v)| limited(stat, group, v, "battle:for the first 4 turns")).into_iter().chain([bonus("hp", "other", -30.)]).collect(),
        ("a10", _) => vec![limited("plain_damage", "other", 1_000_000., "cost:Take 5% damage based on max HP every turn")],
        ("a9", _) => [("ougi_damage", 100.), ("ougi_damage_cap", 30.)]
            .map(|(stat, v)| limited(stat, "other", v, "cost:Take 10,000 Plain DMG upon charge attack")).into(),
        _ => vec![],
    }
}

/// What the pack leaves out of these options, by skill level. From the `opus` section of the values with the digest
/// 1c3401e4082682b576739b55289a7268c2a549b308dc78856f59b5a47f67b731.
fn opus_extra(slot: u32, key: &str, skill_level: u32) -> Vec<(&'static str, f64)> {
    match (slot, key, skill_level) {
        (2, "a3", _) => vec![("ougi_damage_cap", 50.)],
        (2, "a4", _) => vec![("chain_cap", 50.)],
        (3, "a7", 20) => vec![("chain_damage", 16.5), ("chain_cap", 7.8)],
        _ => vec![],
    }
}

impl Opus {
    pub fn new(element: Element) -> Self { Self { element, stages: BTreeMap::new(), top: None, draconic: false } }

    /// Adds the weapon at its highest uncap.
    pub fn add_top(&mut self, stars: u32, item: GridWeapon, unused: &BTreeMap<u32, String>) {
        self.add(stars, item, unused);
        self.top = Some(stars);
    }

    /// Adds the weapon at one uncap, completing the options the engine knows and dropping the others.
    /// `unused` names the skill of each slot before the player chose one.
    pub fn add(&mut self, stars: u32, mut item: GridWeapon, unused: &BTreeMap<u32, String>) {
        let draconic = item.series.as_deref().is_some_and(|s| DRACONIC.contains(&s));
        self.draconic = draconic;
        for (slot, options) in &mut item.key_slots {
            let known = if draconic { DRACONIC_OPTIONS } else { OPUS_OPTIONS }.iter().find(|(s, _)| s == slot).map_or(&[][..], |(_, keys)| keys);
            options.retain(|o| known.contains(&o.key.as_str()));
            for o in options.iter_mut() {
                let group = o.bonuses.first().map_or("other", |b| b.group.as_str()).to_string();
                let condition = o.bonuses.first().and_then(|b| b.condition.clone());
                for (stat, value) in if draconic { draconic_extra } else { opus_extra }(*slot, &o.key, item.skill_level) {
                    if o.bonuses.iter().any(|b| b.stat == stat) { continue; }
                    o.bonuses.push(Bonus { condition: condition.clone(), ..bonus(stat, &group, value) });
                }
            }
            if !draconic && *slot == 3 {
                for o in options.iter_mut().filter(|o| o.bonuses.is_empty()) { o.bonuses = opus_unread(&o.key, item.skill_level); }
            }
            options.retain(|o| !o.bonuses.is_empty());
            // Nothing says that a player used a pendulum, a chain or a teluma at all.
            options.extend(unused.get(slot).map(|name| engine::KeyOption { key: NO_KEY.into(), name: name.clone(), bonuses: vec![] }));
        }
        self.stages.insert((stars, item.skill_level), item);
    }

    pub fn has(&self, stars: u32) -> bool { self.stages.keys().any(|k| k.0 == stars) }

    /// The highest skill level with values that isn't above this one.
    pub fn skill_level(&self, stars: u32, most: u32) -> Option<u32> {
        self.skill_levels(stars, most).next()
    }

    /// Reviewed levels at these stars, highest first.
    pub fn skill_levels(&self, stars: u32, most: u32) -> impl Iterator<Item = u32> + '_ {
        self.stages.range((stars, 0)..=(stars, most)).rev().map(|(key, _)| key.1)
    }

    /// The stage of these stars with the highest skill level. All have the same slots.
    fn best(&self, stars: u32) -> Option<&GridWeapon> { self.stages.range((stars, 0)..=(stars, u32::MAX)).next_back().map(|(_, w)| w) }

    /// Whether there are values for these stars and the weapon goes further.
    pub fn has_below_top(&self, stars: u32) -> bool { self.has(stars) && self.top != Some(stars) }

    /// The lowest stars at which the player chooses a skill for this slot.
    pub fn opens(&self, slot: u32) -> Option<u32> {
        // From level 150, also where the pack has no values for 4 stars.
        if slot == 2 && self.stages.values().any(|w| w.series.as_deref() == Some(DRACONIC[0])) { return Some(4); }
        self.stages.iter().find(|(_, w)| w.key_slots.iter().any(|(s, _)| *s == slot)).map(|(k, _)| k.0)
    }

    /// Whether the engine can use this option once its slot is open.
    pub fn knows(&self, slot: u32, key: &str) -> bool {
        self.stages.values().flat_map(|w| &w.key_slots).any(|(s, options)| *s == slot && options.iter().any(|o| o.key == key))
    }

    /// Every way to fill the slots nobody stated, with skills that change what the engine ranks and have no drawback.
    pub fn assumable(&self, stars: u32, stated: &Skills, transcended: bool) -> Vec<Skills> {
        assumable(&self.gaps(stars, stated), stated, |slot| {
            let mut keys = match (self.draconic, slot) {
                (true, 3) => vec!["a1", "a2"],
                (false, 2) => vec!["a1"],
                (false, 3) => vec!["a1", "a2", "a3", "a5", "a6", "a7"],
                _ => vec![],
            };
            if transcended && !self.draconic && slot == 3 { keys.push("a12"); }
            keys.into_iter().filter(|k| self.knows(slot, k)).collect()
        })
    }

    /// Options with known values for every slot. They only stand for "the skills are stated".
    pub fn any_skills(&self) -> Skills {
        self.stages.values().flat_map(|w| &w.key_slots).filter_map(|(slot, options)| Some((*slot, options.first()?.key.clone()))).collect()
    }

    /// Skills of slots that aren't open yet at these stars don't matter.
    pub fn gaps(&self, stars: u32, skills: &Skills) -> Vec<SkillGap> {
        self.best(stars).into_iter().flat_map(|w| &w.key_slots).filter_map(|(slot, options)| match skills.get(slot) {
            None => Some(SkillGap::NotStated(*slot)),
            Some(key) => (!options.iter().any(|o| o.key == *key)).then_some(SkillGap::NoValues(*slot)),
        }).collect()
    }

    /// The weapon with the stated skills. It keeps only those options, so that each effect has its name.
    pub fn at(&self, stars: u32, skills: &Skills, skill_level: u32) -> Option<GridWeapon> {
        let mut item = self.stages.get(&(stars, skill_level)).filter(|_| self.gaps(stars, skills).is_empty())?.clone();
        item.bonuses = item.fixed.clone();
        for (slot, options) in &mut item.key_slots {
            options.retain(|o| skills.get(slot) == Some(&o.key));
            // Known for these stars, but without a value at this skill level.
            if options.is_empty() { return None; }
            item.bonuses.extend(options.iter().flat_map(|o| o.bonuses.iter().cloned()));
        }
        item.chosen = vec![0; item.key_slots.len()];
        item.unread_skills = 0;
        Some(item)
    }
}

/// The mark of what amplifies damage without adding up.
pub(super) const AMPLIFY_ONCE: &str = "unique:Seraphic amplification";

/// What amplifies elemental damage against the weaker element, from the first skill of a Seraphic weapon or
/// Fulgor Impetus of an Ultima. "Only the highest counts" among all of them, and none has to be the main weapon.
///
/// From the `amplify_stacking` section of the values with the digest
/// baf1884f5ac956df855af1f96e5920ead4a6080a1f78dbc174ebec74ad5ff2fb.
pub(super) fn amplify(percent: f64) -> Bonus {
    Bonus { condition: Some(format!("advantage;{AMPLIFY_ONCE}")), ..bonus("damage_amp", "other", percent) }
}

/// The percentage of a Seraphic weapon's first skill, if its text is exactly the known one for this element.
pub(super) fn seraphic(element: Element, text: &str) -> Option<f64> {
    let foe = Element::PLAYABLE.into_iter().find(|foe| element.advantage() == Some(*foe))?;
    let name = |e: Element| serde_json::to_value(e).ok()?.as_str().map(str::to_string);
    let text = text.to_lowercase();
    text.strip_prefix(&format!("amplify {} allies' damage against {} foes by ", name(element)?, name(foe)?))?.strip_suffix("%.")?.parse().ok()
}

/// The second skill of a Celestial weapon at level 200, which the pack doesn't read. All ten have the same
/// numbers. Everyone gets the first part, and users of the weapon's type the rest up to their own number.
///
/// From the `second_skill` section of the values with the digest
/// 18de75bb035b108b29068e8d7e6ca2774daacd9d8812d85d6deb673451e92ae1. The pages don't say which weapon level
/// their numbers belong to. They include Elemental ATK, which only the text for level 200 has.
pub(super) fn celestial(weapon_type: &str) -> Vec<Bonus> {
    [
        // Stat, group, everyone's, a user's.
        ("atk", "ex", 20., 40.), ("atk", "elemental", 0., 10.), ("double_attack_rate", "other", 10., 15.), ("triple_attack_rate", "other", 5., 10.),
        ("ougi_damage", "other", 10., 20.), ("ougi_damage_cap", "other", 5., 15.), ("damage_cap", "other", 5., 10.),
    ].into_iter().flat_map(|(stat, group, all, own)| {
        let more = Bonus { condition: Some(format!("users:{weapon_type}")), ..bonus(stat, group, own - all) };
        (all > 0.).then(|| bonus(stat, group, all)).into_iter().chain([more])
    }).collect()
}

pub(super) fn load() -> (BTreeMap<String, Grand>, BTreeMap<String, Sword>) {
    let file: File = serde_json::from_str(include_str!("../../data/weapon_stages.json")).expect("a valid data file");
    assert!(file.format == 3 && file.evidence_sha256 == EVIDENCE && file.page_sha256 == PAGE, "another version of the weapon data");
    let swords = file.swords.into_values().flat_map(|k| {
        let Kind { stars, types, slots } = k;
        types.into_iter().flat_map(move |(users, OfType { names, weapons })| {
            let mut slots = slots.clone();
            for (key, choice) in slots.get_mut(&1).expect("a first skill") {
                choice.name = names[key].clone();
                // The skill's own users: "dagger_atk".
                choice.effects = choice.effects.take().map(|e| e.into_iter()
                    .map(|(stat, v)| (stat.strip_prefix("specialty_").map_or(stat.clone(), |s| format!("{users}_{s}")), v)).collect());
            }
            weapons.into_iter().map(move |(id, element)| (id, Sword { element, stars, slots: slots.clone() }))
        }).collect::<Vec<_>>()
    }).collect();
    (file.grand, swords)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skills(list: &[(u32, &str)]) -> Skills {
        list.iter().map(|(slot, key)| (*slot, key.to_string())).collect()
    }

    /// Against the tables of the game's wiki as D2.2 recorded them, written out by hand.
    #[test]
    fn grand_values_are_exact_points() {
        let (grand, _) = load();
        assert_eq!(grand.len(), 10);
        let of = |id: &str, level| grand[id].bonuses(level).map(|list| {
            let mut all: Vec<_> = list.into_iter().map(|(_, b)| (b.stat, b.value)).collect();
            all.sort_by(|a, b| a.partial_cmp(b).unwrap());
            all
        });
        let as_list = |list: &[(&str, f64)]| Some(list.iter().map(|(s, v)| (s.to_string(), *v)).collect::<Vec<_>>());
        assert_eq!(of("1040502500", 15), as_list(&[("atk", 22.), ("critical_rate", 6.5), ("double_attack_rate", 5.)]));
        assert_eq!(of("1040504300", 15), as_list(&[("atk", 12.), ("atk", 22.), ("triple_attack_rate", 2.)]));
        assert_eq!(of("1040108200", 15), as_list(&[("atk", 12.), ("atk", 22.), ("hp", 12.)]));
        assert_eq!(of("1040612700", 15), as_list(&[("atk", 20.), ("critical_rate", 12.), ("double_attack_rate", 3.5), ("triple_attack_rate", 3.5)]));
        assert_eq!(of("1040105400", 10), as_list(&[("atk", 12.), ("atk", 17.), ("double_attack_rate", 3.5)]));
        for id in grand.keys() { assert_eq!(of(id, 14), None, "no value between two points"); }
    }

    #[test]
    fn swords_need_every_skill_stated_and_published() {
        let (_, swords) = load();
        assert_eq!(swords.len(), 120);
        // Each type has its own name and users for the same values.
        let bow = swords["1040707100"].at(&skills(&[(1, "a2"), (2, "a4"), (3, "a2")]), 15).unwrap();
        assert_eq!(bow.dominion(), Some(("bow", 20., 15.)));
        assert_eq!(bow.skills["bow_atk"], "Arcus Parity");
        let (atma, ultima) = (&swords["1040011800"], &swords["1040012400"]);
        assert_eq!((atma.element, atma.stars, ultima.stars), (Element::Dark, 3, 5));
        let full = skills(&[(1, "a1"), (2, "a4"), (3, "a2")]);
        assert_eq!(ultima.gaps(&full), vec![]);
        assert_eq!(ultima.gaps(&skills(&[(1, "a1"), (2, "a4")])), vec![SkillGap::NotStated(3)]);
        assert_eq!(ultima.gaps(&skills(&[(1, "a9"), (2, "a4"), (3, "a2")])), vec![SkillGap::Unknown(1)]);
        assert_eq!(ultima.at(&skills(&[(1, "none"), (2, "none"), (3, "none")]), 15).unwrap().dominion(), Some(("sabre", 20., 15.)));
        assert_eq!(atma.at(&skills(&[(1, "a6")]), 20).unwrap().effects["critical_rate"], 20.);
        // Arcanum and Fortis are disputed.
        let arcanum = skills(&[(1, "a6"), (2, "a3"), (3, "a1")]);
        assert_eq!(ultima.gaps(&arcanum), vec![]);
        assert!(ultima.disputed(2, "a3") && ultima.disputed(3, "a1") && !ultima.disputed(2, "a1"));
        assert_eq!(ultima.at(&arcanum, 20).unwrap().effects, ultima.at(&skills(&[(1, "a6"), (2, "none"), (3, "none")]), 20).unwrap().effects);
        // What can be assumed never includes them, and keeps what is stated.
        assert_eq!(ultima.assumable(&Skills::new()), [skills(&[(1, "a1"), (2, "none"), (3, "a3")])]);
        assert!(ultima.assumable(&skills(&[(2, "a4")])).iter().all(|s| s[&2] == "a4" && s[&3] == "a3"));
        assert!(ultima.assumable(&full).is_empty() && ultima.assumable(&skills(&[(1, "a9")])).is_empty());
        assert_eq!(atma.gaps(&full), vec![SkillGap::Unknown(2), SkillGap::Unknown(3)], "an Atma has one slot");
        assert_eq!(atma.gaps(&Skills::new()), vec![SkillGap::NotStated(1)]);
        assert_eq!(ultima.at(&full, 20).unwrap().dominion(), Some(("sabre", 35., 20.)));
        assert_eq!(atma.at(&skills(&[(1, "a1")]), 10).unwrap().dominion(), Some(("sabre", 25., 10.)));
        assert_eq!(atma.at(&skills(&[(1, "a3")]), 10).unwrap().dominion(), Some(("sabre", 15., 20.)));
        assert!(atma.at(&skills(&[(1, "a1")]), 9).is_none());
    }
}
