//! Reviewed class equipment identities, legality and bounded opening-action evidence.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Element;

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
    Partial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OptionProfile {
    pub id: &'static str,
    name: &'static str,
    slot: Slot,
    pub classes: &'static [&'static str],
    source: &'static str,
    effects: Effects,
    #[serde(skip)]
    opening: Option<OpeningRule>,
}

impl OptionProfile {
    const fn manatura(id: &'static str, name: &'static str) -> Self {
        Self { id, name, slot: Slot::Manatura, classes: MANATURA_CLASSES, source: MANATURA_SOURCE, effects: Effects::Unsupported, opening: None }
    }

    const fn with_opening(self, rule: OpeningRule) -> Self {
        Self { effects: Effects::Partial, opening: Some(rule), ..self }
    }

    pub(crate) fn for_class(self, class: &str) -> Self {
        if self.opening.is_some_and(|rule| rule.class != class) {
            Self { opening: None, effects: Effects::Unsupported, ..self }
        } else {
            self
        }
    }

    /// Reports only the packet attributable to the explicitly stated opening.
    pub(crate) fn assess_opening(
        &self, class_confirmed: bool, normal_plan: bool, element: Element, facts: Option<&Opening>,
    ) -> Option<OpeningAssessment> {
        Some(self.opening?.assess(class_confirmed, normal_plan, element, facts))
    }
}

/// These stable SIERO keys are anchored to exact reviewed names.
pub const OPTIONS: &[OptionProfile] = &[
    OptionProfile::manatura("manatura:agastia-simulacrum", "Agastia Simulacrum"),
    OptionProfile::manatura("manatura:hexachromatic-simulacrum", "Hexachromatic Simulacrum"),
    OptionProfile::manatura("manatura:leviathan-mino", "Leviathan Mino"),
    OptionProfile::manatura("manatura:ouroboros-mino", "Ouroboros Mino").with_opening(OpeningRule {
        class: "130501_wa", own_crests: 1, hits: 6,
    }),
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
    Specific {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opening: Option<Opening>,
    },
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
    pub profile: OptionProfile,
    pub ownership: Known,
}

#[derive(Debug, Serialize)]
pub struct Decision {
    pub choice: Selection,
    pub equipped: Option<Equipped>,
    /// Compatible options for the selected class, including unresolved ownership.
    pub compatible: Vec<Candidate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening: Option<OpeningAssessment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    /// One stated action, not a plan inferred from the team's tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<OpeningAction>,
    /// The foe must still be an eligible target as the packet starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<OpeningTarget>,
    /// Crests on the MC at the trigger, after the stated action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crest: Option<Crest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningAction { McNormalAttack, NoMcNormalAttack }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningTarget { SingleRaidFoe, Other }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crest {
    pub element: Element,
    pub count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum OpeningAssessment {
    /// Packet size in the stated scenario. Neither actual damage nor raid or rank credit.
    Counted { hits: u8, element: Element, recipient: OpeningTarget, charge_bar_cost: u8 },
    Withheld { reason: OpeningGap },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningGap {
    ClassNotConfirmed,
    NeedsNormalPlan,
    ActionUnknown,
    NoNormalAttack,
    TargetUnverified,
    CrestUnknown,
    CrestElementMismatch,
    InvalidCrestCount,
    BelowCrestThreshold,
}

/// An after-normal-action packet with a reviewed zero-bar path and an own-element crest gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OpeningRule {
    class: &'static str,
    own_crests: u8,
    hits: u8,
}

impl OpeningRule {
    fn assess(self, class_confirmed: bool, normal_plan: bool, element: Element, facts: Option<&Opening>) -> OpeningAssessment {
        use OpeningGap::*;
        let ready = || -> Result<(), OpeningGap> {
            if !class_confirmed { return Err(ClassNotConfirmed); }
            if !normal_plan { return Err(NeedsNormalPlan); }
            let facts = facts.ok_or(ActionUnknown)?;
            match facts.action.ok_or(ActionUnknown)? {
                OpeningAction::McNormalAttack => {}
                OpeningAction::NoMcNormalAttack => return Err(NoNormalAttack),
            }
            if facts.target != Some(OpeningTarget::SingleRaidFoe) { return Err(TargetUnverified); }
            let crest = facts.crest.ok_or(CrestUnknown)?;
            if !Element::PLAYABLE.contains(&element) || crest.element != element { return Err(CrestElementMismatch); }
            if crest.count > 5 { return Err(InvalidCrestCount); }
            if crest.count < self.own_crests { return Err(BelowCrestThreshold); }
            Ok(())
        };
        match ready() {
            Ok(()) => OpeningAssessment::Counted { hits: self.hits, element, recipient: OpeningTarget::SingleRaidFoe, charge_bar_cost: 0 },
            Err(reason) => OpeningAssessment::Withheld { reason },
        }
    }
}
