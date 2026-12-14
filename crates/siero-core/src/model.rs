//! Game data model.
//!
//! Everything that changes a number is an [`Effect`], whatever its source.
//! Items (weapons, summons, characters) are records that own effects plus metadata.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Element {
    Fire,
    Water,
    Earth,
    Wind,
    Light,
    Dark,
    /// Element-agnostic items, such as some class weapons.
    Any,
}

impl Element {
    pub const PLAYABLE: [Element; 6] = [
        Element::Fire,
        Element::Water,
        Element::Earth,
        Element::Wind,
        Element::Light,
        Element::Dark,
    ];

    /// The element this one is strong against.
    pub fn advantage(self) -> Option<Element> {
        match self {
            Element::Fire => Some(Element::Wind),
            Element::Water => Some(Element::Fire),
            Element::Earth => Some(Element::Water),
            Element::Wind => Some(Element::Earth),
            Element::Light => Some(Element::Dark),
            Element::Dark => Some(Element::Light),
            Element::Any => None,
        }
    }
}

/// The additive buckets of the damage formula. Values add inside a bucket;
/// buckets multiply with each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModifierGroup {
    Normal,
    Omega,
    Ex,
    Elemental,
    /// Effects that sit outside the main buckets and multiply on their own.
    Unique,
    /// Not part of the attack formula (rates, caps, flat additions).
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stat {
    Atk,
    Hp,
    Defense,
    DoubleAttackRate,
    TripleAttackRate,
    CriticalRate,
    CriticalDamage,
    DamageCap,
    SkillDamageCap,
    OugiDamage,
    OugiDamageCap,
    ChainBurstDamage,
    ChargeBarGain,
    Echo,
    /// ATK that rises as HP falls.
    Enmity,
    /// ATK that rises with HP.
    Stamina,
    DebuffResistance,
    Healing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    WeaponSkill,
    CharacterSkill,
    SupportSkill,
    SummonAura,
    Class,
    Buff,
}

/// How far a value can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Certainty {
    /// Published by the game or verified by datamining.
    Documented,
    /// Community estimate from testing.
    Estimated,
    /// Not tested yet; shown with a warning.
    Untested,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effect {
    pub source_kind: SourceKind,
    pub source_id: String,
    pub stat: Stat,
    pub modifier_group: ModifierGroup,
    /// Values by skill level or uncap stage; index 0 = lowest.
    pub values: Vec<f64>,
    pub condition: Option<String>,
    pub duration: Option<u32>,
    pub stack_group: Option<String>,
    pub cap: Option<f64>,
    pub certainty: Certainty,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Weapon {
    pub id: String,
    pub name: String,
    pub series: Option<String>,
    pub rarity: String,
    pub element: Element,
    pub weapon_type: String,
    pub max_uncap: u8,
    pub atk_max: Option<u32>,
    pub hp_max: Option<u32>,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summon {
    pub id: String,
    pub name: String,
    pub series: Option<String>,
    pub rarity: String,
    pub element: Element,
    pub max_uncap: u8,
    pub atk_max: Option<u32>,
    pub hp_max: Option<u32>,
    pub aura: Option<String>,
    pub sub_aura: Option<String>,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Character {
    pub id: String,
    pub name: String,
    pub title: Option<String>,
    pub rarity: String,
    pub element: Element,
    pub style: Option<String>,
    pub race: Option<String>,
    pub specialty: Option<String>,
    pub max_uncap: u8,
    pub image: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advantage_wheel_is_closed() {
        for el in Element::PLAYABLE {
            let strong = el.advantage().unwrap();
            assert_ne!(el, strong);
            assert!(Element::PLAYABLE.contains(&strong));
        }
    }

    #[test]
    fn enums_serialise_as_wiki_strings() {
        assert_eq!(serde_json::to_string(&Element::Fire).unwrap(), "\"fire\"");
        assert_eq!(
            serde_json::to_string(&ModifierGroup::Omega).unwrap(),
            "\"omega\""
        );
        assert_eq!(
            serde_json::to_string(&Stat::DoubleAttackRate).unwrap(),
            "\"double_attack_rate\""
        );
    }
}
