//! Grand weapons and Atma and Ultima Swords at their highest supported stage.
//!
//! The pack misses the second effect of several Grand skills and the HP of every sword skill.
//! `data/weapon_stages.json` has the reviewed values. `pipeline/tools/weapon_stages.py` writes it
//! from the D2.2 evidence, whose digest it carries.
use super::*;

const EVIDENCE: &str = "cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f";

/// The skills a player chose for a copy, by slot, as the catalog's keys.
pub type Skills = BTreeMap<u32, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    evidence_sha256: String,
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
    weapons: BTreeMap<String, Element>,
    slots: BTreeMap<u32, BTreeMap<String, Choice>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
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

/// A sword whose skills the player chooses. Only one of these fits in a grid.
#[derive(Debug, Clone)]
pub(super) struct Sword {
    pub element: Element,
    pub stars: u32,
    slots: BTreeMap<u32, BTreeMap<String, Choice>>,
}

/// Why the stated skills don't describe the sword at its highest stage.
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
            let known = found.effects.as_ref().is_some_and(|e| !e.values().any(|v| matches!(v, Value::Disputed(()))));
            (!known).then_some(SkillGap::NoValues(slot))
        }).collect()
    }

    /// The stated skills at a skill level, if every value is published there.
    pub fn at(&self, skills: &Skills, skill_level: u32) -> Option<progression::Configured> {
        if !self.gaps(skills).is_empty() { return None; }
        let (mut names, mut effects) = (Vec::new(), Vec::new());
        for (slot, key) in skills {
            let skill = &self.slots[slot][key];
            for (stat, value) in skill.effects.as_ref()? {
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

pub(super) fn load() -> (BTreeMap<String, Grand>, BTreeMap<String, Sword>) {
    let file: File = serde_json::from_str(include_str!("../../data/weapon_stages.json")).expect("a valid data file");
    assert!(file.format == 1 && file.evidence_sha256 == EVIDENCE, "another version of the weapon data");
    let swords = file.swords.into_values().flat_map(|k| {
        let Kind { stars, weapons, slots } = k;
        weapons.into_iter().map(move |(id, element)| (id, Sword { element, stars, slots: slots.clone() }))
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
        assert_eq!(swords.len(), 12);
        let (atma, ultima) = (&swords["1040011800"], &swords["1040012400"]);
        assert_eq!((atma.element, atma.stars, ultima.stars), (Element::Dark, 3, 5));
        let full = skills(&[(1, "a1"), (2, "a4"), (3, "a2")]);
        assert_eq!(ultima.gaps(&full), vec![]);
        assert_eq!(ultima.gaps(&skills(&[(1, "a1"), (2, "a4")])), vec![SkillGap::NotStated(3)]);
        assert_eq!(ultima.gaps(&skills(&[(1, "a9"), (2, "a4"), (3, "a2")])), vec![SkillGap::Unknown(1)]);
        // Ars has no published numbers. Arcanum and Fortis are disputed.
        assert_eq!(ultima.gaps(&skills(&[(1, "a6"), (2, "a3"), (3, "a1")])), vec![SkillGap::NoValues(1), SkillGap::NoValues(2), SkillGap::NoValues(3)]);
        assert_eq!(atma.gaps(&full), vec![SkillGap::Unknown(2), SkillGap::Unknown(3)], "an Atma has one slot");
        assert_eq!(atma.gaps(&Skills::new()), vec![SkillGap::NotStated(1)]);
        assert_eq!(ultima.at(&full, 20).unwrap().dominion(), Some((35., 20.)));
        assert_eq!(atma.at(&skills(&[(1, "a1")]), 10).unwrap().dominion(), Some((25., 10.)));
        assert_eq!(atma.at(&skills(&[(1, "a3")]), 10).unwrap().dominion(), Some((15., 20.)));
        assert!(atma.at(&skills(&[(1, "a1")]), 9).is_none());
    }
}
