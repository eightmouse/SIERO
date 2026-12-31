//! The twelve Omega and Optimus summons by stage.
//!
//! The pack has their transcended values only. `data/summon_stages.json` holds the approved
//! values below that. `pipeline/tools/summon_stages.py` writes it from the evidence, whose digest
//! it carries.
use super::aura::{Aura, AuraText};
use super::*;
use std::collections::HashMap;

/// The approved evidence.
const EVIDENCE: &str = "66036023ff46b54d1d5e0115be0e77ea512753b2963f4dd0f90728ea2ad2422e";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    evidence_sha256: String,
    summons: HashMap<String, Stages>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stages {
    #[allow(dead_code)]
    name: String,
    pub element: Element,
    group: String,
    /// The main and support aura in percent, by stars. 1 and 2 stars aren't published.
    aura: BTreeMap<u32, f64>,
    /// ATK and HP by exact level.
    stats: BTreeMap<u32, (f64, f64)>,
}

pub(super) fn load() -> HashMap<String, Stages> {
    let file: File = serde_json::from_str(include_str!("../../data/summon_stages.json")).expect("a valid data file");
    assert!(file.format == 1 && file.evidence_sha256 == EVIDENCE, "another version of the summon data");
    file.summons
}

impl Stages {
    /// The stars with a known aura.
    pub fn stars(&self) -> Vec<u32> {
        self.aura.keys().copied().collect()
    }

    pub fn aura(&self, stars: u32) -> Option<Aura> {
        let boost = Bonus {
            condition: Some(format!("element:{}", format!("{:?}", self.element).to_lowercase())),
            ..bonus("aura_boost", &self.group, *self.aura.get(&stars)?)
        };
        Some(Aura { text: AuraText::Read, effects: vec![boost], withheld: vec![], wings: None, trance: None })
    }

    /// ATK and HP of an owned copy. No source says which level a star ends at, so the usual cap
    /// only refuses what looks impossible. It never supplies a level.
    pub fn stats(&self, stars: u32, level: u32) -> Option<(f64, f64)> {
        let usual = match stars { 3 => 100, 4 => 150, 5 => 200, _ => return None };
        self.stats.get(&level).filter(|_| level <= usual).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_match_the_approved_table() {
        let all = load();
        assert_eq!(all.len(), 12);
        for element in Element::PLAYABLE {
            for (group, values) in [("omega", [50., 100., 120., 140.]), ("normal", [80., 120., 140., 150.])] {
                let [s] = all.values().filter(|s| s.element == element && s.group == group).collect::<Vec<_>>()[..] else { panic!("{element:?} {group}") };
                assert_eq!(s.stars(), [0, 3, 4, 5]);
                for (stars, value) in [0, 3, 4, 5].into_iter().zip(values) {
                    let aura = s.aura(stars).unwrap();
                    let [b] = &aura.effects[..] else { panic!() };
                    assert_eq!((b.stat.as_str(), b.group.as_str(), b.value), ("aura_boost", group, value));
                    for other in Element::PLAYABLE { assert_eq!(engine::applies_to_element(b, other), other == element); }
                }
                for stars in [1, 2, 6] { assert!(s.aura(stars).is_none()); }
            }
        }
        // Read from the source pages by hand.
        let agni = &all["2040094000"];
        assert_eq!((agni.name.as_str(), agni.stats(3, 100), agni.stats(5, 200)), ("Agni", Some((2270., 770.)), Some((3685., 1253.))));
        assert_eq!(all["2040046000"].stats(4, 150), Some((1975., 776.)));
        // Levels without values, above the usual cap, and stars without values.
        for (stars, level) in [(5, 180), (5, 250), (4, 200), (3, 150), (0, 1), (2, 100)] { assert_eq!(agni.stats(stars, level), None); }
    }

    /// The pack lists these at 6 stars and keeps the aura text of 5 stars. Both say the same.
    #[test]
    #[ignore = "needs the development game pack in SIERO_PACK"]
    fn the_pack_agrees_at_5_stars() {
        let db = Connection::open(std::env::var("SIERO_PACK").unwrap()).unwrap();
        for (id, s) in load() {
            let (name, text): (String, String) = db.query_row("SELECT name,aura FROM summons WHERE id=?1", [&id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            assert_eq!(name, s.name);
            let read = Aura::read(&text, engine::summon_auras(&db, &id, "main").unwrap());
            assert_eq!(format!("{:?}", read.effects), format!("{:?}", s.aura(5).unwrap().effects), "{name}");
        }
    }
}
