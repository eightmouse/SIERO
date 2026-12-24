//! An automatic answer as the app receives it: the team in the same shape as any other, and
//! beside it what only holds for a player's own Inventory. UIDs and revisions are decimal text.

use super::automatic::{Answer, Compared};
use super::*;
use crate::composition::assumptions::Gap;
use crate::composition::runtime::{Blocker, Disposition};
use crate::inventory::Field;

#[derive(Debug, Serialize)]
pub struct Reply {
    /// Exactly one of the two is there.
    pub team: Option<Team>,
    pub refusal: Option<Reason>,
    pub personal: Personal,
}

#[derive(Debug, Serialize)]
pub struct Team {
    pub element: Element,
    #[serde(flatten)]
    pub build: Build,
}

#[derive(Debug, Serialize)]
pub struct Personal {
    pub inventory_revision: String,
    /// The class packages, support summon and settings that were used.
    pub request: Request,
    pub support: Option<Borrowed>,
    pub compared: Compared,
    pub same_classes: Vec<String>,
    pub pruned: Option<Pruned>,
    pub refused_classes: Vec<RefusedClass>,
    /// Every registered copy, in kind and UID order. Empty for an unsupported encounter.
    pub copies: Vec<Registered>,
}

#[derive(Debug, Serialize)]
pub struct RefusedClass {
    pub class: String,
    pub why: Vec<JobGap>,
}

#[derive(Debug, Serialize)]
pub struct Registered {
    pub kind: Kind,
    pub uid: String,
    pub item_id: String,
    #[serde(flatten)]
    pub fate: Fate,
}

#[derive(Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Fate {
    /// `position` counts within the team's characters, weapons or summons.
    Selected {
        position: usize,
        standing: Standing,
        uncap: Setting<u32>,
        level: Option<Setting<u32>>,
        skill_level: Option<Setting<u32>>,
        limits: Vec<Limit>,
    },
    NotChosen,
    NotShortlisted,
    SpareSummon,
    OtherElement,
    NoCurrentProfile { gaps: Vec<Gap> },
    Unusable { why: Unusable },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unusable {
    /// It works once the player states its selectable skills.
    SkillsNotStated,
    /// SIERO has no values or rules for this item or state.
    Unsupported(Vec<Unsupported>),
    /// Recorded values that can't belong to the same copy.
    Contradictory(Vec<Field>),
    /// The copy couldn't be matched safely.
    Withheld(Vec<Blocker>),
}

fn registered(rules: &Rules, copy: Reviewed, progression: Progression) -> Registered {
    let Reviewed { asset: Asset { candidate, state }, outcome } = copy;
    let fate = match outcome {
        Outcome::Selected { position, standing } => {
            let (profile, _) = usable(&state, progression).expect("a selected copy has a profile");
            Fate::Selected { position, standing, uncap: profile.uncap, level: profile.level, skill_level: profile.skill_level, limits: profile.limits.clone() }
        }
        Outcome::NotChosen => Fate::NotChosen,
        Outcome::NotShortlisted => Fate::NotShortlisted,
        Outcome::SpareSummon => Fate::SpareSummon,
        Outcome::OtherElement => Fate::OtherElement,
        Outcome::NoCurrentProfile => Fate::NoCurrentProfile {
            gaps: match state { State::Resolved { current: Err(gaps), .. } => gaps, _ => vec![] },
        },
        Outcome::Unusable => Fate::Unusable { why: match state {
            State::Unsupported(why) => Unusable::Unsupported(why),
            State::Contradictory(fields) => Unusable::Contradictory(fields),
            State::Withheld | State::Resolved { .. } => Unusable::Withheld(match candidate.disposition {
                // Nothing is wrong with the record. SIERO has to know the skills, or can't use them yet.
                Disposition::Withheld(blockers) if matches!(blockers[..], [Blocker::UnresolvedWeaponOptions(_)]) =>
                    return Registered {
                        kind: candidate.kind, uid: candidate.uid.to_string(),
                        fate: Fate::Unusable { why: if rules.selectable(&candidate.item_id) { Unusable::SkillsNotStated }
                            else { Unusable::Unsupported(vec![Unsupported::SelectableSkills]) } },
                        item_id: candidate.item_id,
                    },
                Disposition::Withheld(blockers) => blockers,
                Disposition::PendingRules { .. } => vec![],
            }),
        } },
    };
    Registered { kind: candidate.kind, uid: candidate.uid.to_string(), item_id: candidate.item_id, fate }
}

impl Reply {
    pub fn new(rules: &Rules, answer: Answer) -> Self {
        let Answer { request, compared, same_classes, result } = answer;
        let progression = request.progression;
        let copies = |list: Vec<Reviewed>| list.into_iter().map(|c| registered(rules, c, progression)).collect();
        match result {
            Ok(found) => {
                let Recommendation { identity, element, build, support, pruned, assets, refused_jobs } = *found;
                Reply {
                    team: Some(Team { element, build }),
                    refusal: None,
                    personal: Personal {
                        inventory_revision: identity.inventory_revision.to_string(), request, support: Some(support), compared, same_classes,
                        pruned: Some(pruned), copies: copies(assets),
                        refused_classes: refused_jobs.into_iter().map(|(class, why)| RefusedClass { class, why }).collect(),
                    },
                }
            }
            Err(refusal) => {
                let Refusal { identity, reason, assets } = *refusal;
                Reply {
                    team: None,
                    refusal: Some(reason),
                    personal: Personal {
                        inventory_revision: identity.inventory_revision.to_string(), request, support: None, compared, same_classes,
                        pruned: None, copies: copies(assets), refused_classes: vec![],
                    },
                }
            }
        }
    }
}
