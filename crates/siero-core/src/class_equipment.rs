//! Reviewed identities and class-slot legality. Combat effects are not evaluated here.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const MANATURA_CLASSES: &[&str] = &["130401_wa", "130501_wa"];
const MANATURA_SOURCE: &str = "https://gbf.wiki/index.php?title=Manatura&oldid=1050583";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Slot {
    Manatura,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Effects {
    Unsupported,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct OptionProfile {
    pub id: &'static str,
    name: &'static str,
    slot: Slot,
    pub classes: &'static [&'static str],
    source: &'static str,
    effects: Effects,
}

impl OptionProfile {
    const fn manatura(id: &'static str, name: &'static str) -> Self {
        Self { id, name, slot: Slot::Manatura, classes: MANATURA_CLASSES, source: MANATURA_SOURCE, effects: Effects::Unsupported }
    }
}

/// These stable SIERO keys are anchored to exact reviewed names.
pub const OPTIONS: &[OptionProfile] = &[
    OptionProfile::manatura("manatura:agastia-simulacrum", "Agastia Simulacrum"),
    OptionProfile::manatura("manatura:hexachromatic-simulacrum", "Hexachromatic Simulacrum"),
    OptionProfile::manatura("manatura:leviathan-mino", "Leviathan Mino"),
    OptionProfile::manatura("manatura:ouroboros-mino", "Ouroboros Mino"),
];

pub fn option(id: &str) -> Option<&'static OptionProfile> {
    OPTIONS.iter().find(|row| row.id == id)
}

pub type Ownership = BTreeMap<String, bool>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Known {
    Owned,
    Absent,
    Unknown,
}

impl Known {
    pub fn read(answers: &Ownership, id: &str) -> Self {
        match answers.get(id) {
            Some(true) => Self::Owned,
            Some(false) => Self::Absent,
            None => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Selection {
    Empty {},
    Automatic {},
    Specific { id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    UnknownOption,
    IncompatibleClass,
    ClassLocked,
    NoCompatibleClass,
    OwnershipUnknown,
    NotOwned,
}

#[derive(Debug, Serialize)]
pub struct Candidate {
    pub id: &'static str,
    pub ownership: Known,
}

#[derive(Debug, Serialize)]
pub struct Equipped {
    #[serde(flatten)]
    pub profile: &'static OptionProfile,
    pub ownership: Known,
}

#[derive(Debug, Serialize)]
pub struct Decision {
    pub choice: Selection,
    pub equipped: Option<Equipped>,
    /// Compatible options for the selected class, including unresolved ownership.
    pub compatible: Vec<Candidate>,
}
