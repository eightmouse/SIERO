//! An automatic answer as the app receives it: the team in the same shape as any other, and
//! beside it what only holds for a player's own Inventory. UIDs and revisions are decimal text.

use super::automatic::{Answer, Compared, Unlock, Used, UsedClass};
use super::*;
use crate::composition::assumptions::{Gap, SkillBasis};
use crate::composition::runtime::{Blocker, Disposition};
use crate::composition::lending::Lending;
use crate::composition::weapon_stages::SkillGap;
use crate::composition::worth::{Criterion, Drawback};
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
    pub support: Option<Lent<Borrowed>>,
    pub compared: Compared,
    pub same_classes: Vec<UsedClass>,
    /// The class and skills of the team, and whether the player said that they are unlocked.
    pub package: Option<Used>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_equipment: Option<crate::class_equipment::Decision>,
    pub sub_aura_slots_stated: bool,
    /// Other summons a friend could lend for this team, the best one first.
    pub other_supports: Vec<Lent<Named>>,
    /// Places the team leaves empty, by kind.
    pub open_places: Vec<Unfilled>,
    /// Copies whose stated skills no longer match the registered item. They have to be stated again.
    pub ignored_weapon_skills: Vec<String>,
    pub pruned: Option<Pruned>,
    pub refused_classes: Vec<RefusedClass>,
    /// Every registered copy, in kind and UID order. Empty for an unsupported encounter.
    pub copies: Vec<Registered>,
}

/// Places the team leaves empty, with the copies that could go there and that SIERO can't use as they are:
/// characters of the team's element, weapons that can do something for it, and any summon.
/// The player could still equip each of them.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Unfilled {
    #[serde(flatten)]
    pub open: OpenPlaces,
    /// The player can settle what is missing: a value, a contradiction or the weapon's skills.
    pub to_settle: usize,
    /// SIERO can't evaluate the item or its state yet. For sub aura slots also the usable summons that are
    /// left over with a sub aura it can't evaluate.
    pub not_supported: usize,
    /// Further copies of a summon. The search takes one of each.
    pub spare: usize,
    /// Usable weapons that a weapon of the team keeps out. None of them counts above.
    pub equip_limit: usize,
}

impl Unfilled {
    fn new(open: OpenPlaces, rules: &Rules, element: Element, copies: &[Registered]) -> Self {
        let mut it = Self { open, to_settle: 0, not_supported: 0, spare: 0, equip_limit: 0 };
        for c in copies.iter().filter(|c| c.kind == it.open.kind.takes()
            && (c.kind == Kind::Summon || rules.catalog_element(c.kind, &c.item_id) == Some(element) || rules.any_element(&c.item_id))) {
            it.equip_limit += usize::from(!c.equip_limit.is_empty());
            match c.fate {
                Fate::SpareSummon => it.spare += 1,
                Fate::NoCurrentProfile { .. } | Fate::Unusable { .. } => if c.fate.to_settle() { it.to_settle += 1 } else { it.not_supported += 1 },
                Fate::NotChosen | Fate::NotShortlisted if it.open.kind == Place::SubAura => it.not_supported += usize::from(rules.unread_sub(&c.item_id, element)),
                _ => {}
            }
        }
        it
    }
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
    /// Weapons of the team that keep this one out, each once. Only for a usable copy that wasn't chosen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub equip_limit: Vec<Taken>,
}

/// By the kind of the copy.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Worth {
    Piece(PieceWorth),
    Character(CharacterWorth),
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
        /// Only for a weapon with selectable skills.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        weapon_skills: Vec<WeaponSkill>,
        /// Not for reserves and the friend's summon.
        #[serde(skip_serializing_if = "Option::is_none")]
        worth: Option<Box<Worth>>,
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

impl Fate {
    /// Whether the copy is unusable only because of something the player can state or correct.
    fn to_settle(&self) -> bool {
        match self {
            Self::NoCurrentProfile { gaps } => !gaps.is_empty()
                && gaps.iter().all(|g| matches!(g, Gap::Unconfirmed(_) | Gap::UncapUnknownAtLevel(_) | Gap::LevelCapUnknown(_))),
            Self::Unusable { why } => match why {
                Unusable::SkillsNotStated | Unusable::Contradictory(_) => true,
                Unusable::Unsupported(why) => matches!(&why[..], [Unsupported::StatedSkills(gaps)] if !gaps.iter().any(|g| matches!(g, SkillGap::NoValues(_)))),
                Unusable::Withheld(blockers) => !blockers.is_empty() && blockers.iter().all(|b| matches!(b, Blocker::Conflict(_))),
            },
            _ => false,
        }
    }
}

fn registered(rules: &Rules, copy: Reviewed, progression: Progression) -> Registered {
    let Reviewed { asset: Asset { candidate, state }, outcome } = copy;
    // Skills are only worth asking for when nothing else keeps the sword out.
    let about_skills = match (&state, &candidate.disposition) {
        (State::Unsupported(why), _) => matches!(why[..], [Unsupported::StatedSkills(_)]),
        (State::Withheld, _) => rules.skills_missing(&candidate),
        _ => false,
    };
    let (state, outcome) = match outcome {
        Outcome::Unusable if about_skills => match rules.beyond_skills(&candidate, progression == Progression::Obtainable) {
            Some(first @ State::Resolved { .. }) => (first, Outcome::NoCurrentProfile),
            Some(first) => (first, outcome),
            None => (state, outcome),
        },
        _ => (state, outcome),
    };
    let to_state = rules.selectable(&candidate.item_id) && rules.skills_missing(&candidate);
    let fate = match outcome {
        Outcome::Selected { position, standing } => {
            let (profile, _) = usable(&state, progression).expect("a selected copy has a profile");
            Fate::Selected { position, standing, uncap: profile.uncap, level: profile.level, skill_level: profile.skill_level, limits: profile.limits.clone(), weapon_skills: vec![], worth: None }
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
                Disposition::Withheld(blockers) if to_state || matches!(blockers[..], [Blocker::UnresolvedWeaponOptions(_)]) =>
                    return Registered {
                        kind: candidate.kind, uid: candidate.uid.to_string(),
                        fate: Fate::Unusable { why: if rules.selectable(&candidate.item_id) { Unusable::SkillsNotStated }
                            else { Unusable::Unsupported(vec![Unsupported::SelectableSkills]) } },
                        item_id: candidate.item_id, equip_limit: vec![],
                    },
                Disposition::Withheld(blockers) => blockers,
                Disposition::PendingRules { .. } => vec![],
            }),
        } },
    };
    Registered { kind: candidate.kind, uid: candidate.uid.to_string(), item_id: candidate.item_id, fate, equip_limit: vec![] }
}

/// A friend's summon. It is never one of the player's, and nothing says that a friend offers it.
#[derive(Debug, Serialize)]
pub struct Lent<T> {
    pub origin: Origin,
    #[serde(flatten)]
    pub summon: T,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin { Borrowed }

#[derive(Debug, Serialize)]
pub struct Named {
    #[serde(flatten)]
    pub support: Support,
    pub name: String,
}

impl Reply {
    pub fn new(rules: &Rules, answer: Answer) -> Self {
        let Answer { request, compared, same_classes, package, class_equipment, sub_aura_slots_stated, other_supports, ignored_weapon_skills, result } = answer;
        let other_supports = other_supports.into_iter().map(|support| Lent { origin: Origin::Borrowed, summon: Named { name: rules.summon(&support.id).unwrap_or_default().into(), support } }).collect();
        let ignored_weapon_skills = ignored_weapon_skills.iter().map(u32::to_string).collect();
        let progression = request.progression;
        let copies = |list: Vec<Reviewed>| list.into_iter().map(|c| registered(rules, c, progression)).collect::<Vec<_>>();
        match result {
            Ok(found) => {
                let Recommendation { identity, element, build, support, open_places, mut equip_limits, mut weapon_skills, pruned, assets, refused_jobs, mut worth } = *found;
                let mut copies = copies(assets);
                for c in copies.iter_mut().filter(|c| c.kind == Kind::Weapon) {
                    c.equip_limit = c.uid.parse().ok().and_then(|uid| equip_limits.remove(&uid)).unwrap_or_default();
                    if let Fate::Selected { weapon_skills: list, .. } = &mut c.fate {
                        *list = c.uid.parse().ok().and_then(|uid| weapon_skills.remove(&uid)).unwrap_or_default();
                    }
                }
                for c in &mut copies {
                    if let Fate::Selected { position, worth: own, .. } = &mut c.fate {
                        *own = match c.kind { Kind::Weapon => worth.weapons.remove(position).map(Worth::Piece), Kind::Summon => worth.summons.remove(position).map(Worth::Piece),
                            Kind::Character => worth.characters.remove(position).map(Worth::Character) }.map(Box::new);
                    }
                }
                let open_places = open_places.into_iter().map(|o| Unfilled::new(o, rules, element, &copies)).collect();
                Reply {
                    team: Some(Team { element, build }),
                    refusal: None,
                    personal: Personal {
                        inventory_revision: identity.inventory_revision.to_string(), request, support: Some(Lent { origin: Origin::Borrowed, summon: support }), compared, same_classes, package, class_equipment, sub_aura_slots_stated, other_supports, ignored_weapon_skills, open_places,
                        pruned: Some(pruned), copies,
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
                        inventory_revision: identity.inventory_revision.to_string(), request, support: None, compared, same_classes, package, class_equipment, sub_aura_slots_stated, other_supports, ignored_weapon_skills, open_places: vec![],
                        pruned: None, copies: copies(assets), refused_classes: vec![],
                    },
                }
            }
        }
    }
}

/// The code of a value: its name, or the name around its data.
fn code(value: impl Serialize) -> String {
    match serde_json::to_value(value).expect("plain data") {
        serde_json::Value::String(s) => s,
        serde_json::Value::Object(o) => o.get("outcome").and_then(|v| v.as_str()).map_or_else(|| o.keys().next().expect("a code").clone(), String::from),
        other => panic!("not a code: {other}"),
    }
}

/// Lists one value of every variant. A new variant doesn't compile until it is added.
macro_rules! every {
    ($type:ty { $($pattern:pat => $value:expr),+ $(,)? }) => {{
        #[allow(dead_code)]
        fn all(value: &$type) { match value { $($pattern => {}),+ } }
        vec![$(code({ let value: $type = $value; value })),+]
    }};
}

/// Every code a reply can contain besides those of the evaluation, by enum name.
pub fn codes() -> BTreeMap<&'static str, Vec<String>> {
    use Unsupported as U;
    let text = String::new;
    BTreeMap::from([
        ("Refusal", every!(Reason {
            Reason::UnsupportedEncounter => Reason::UnsupportedEncounter, Reason::NoClassGiven => Reason::NoClassGiven,
            Reason::TooManyClasses => Reason::TooManyClasses, Reason::Classes(_) => Reason::Classes(vec![]),
            Reason::ClassEquipment(_) => Reason::ClassEquipment(crate::class_equipment::Problem::UnknownOption),
            Reason::NoSupportGiven => Reason::NoSupportGiven, Reason::UnknownSupport => Reason::UnknownSupport,
            Reason::SupportUnsupported(_) => Reason::SupportUnsupported(vec![]), Reason::SupportUncap(_) => Reason::SupportUncap(vec![]),
            Reason::SupportElement => Reason::SupportElement, Reason::SupportAura => Reason::SupportAura,
            Reason::SupportNotAllowed => Reason::SupportNotAllowed,
            Reason::RequiredWeapon(_) => Reason::RequiredWeapon(0), Reason::WeaponSkills(_) => Reason::WeaponSkills(0),
            Reason::TooFew { .. } => Reason::TooFew { kind: Kind::Weapon, usable: 0, needed: 0 },
            Reason::NoMainSummon => Reason::NoMainSummon, Reason::NoTeam(_) => Reason::NoTeam(vec![]), Reason::SearchLimited(_) => Reason::SearchLimited(vec![]),
        })),
        ("Lending", every!(Lending {
            Lending::Checked => Lending::Checked, Lending::NotChecked => Lending::NotChecked, Lending::Never => Lending::Never,
        })),
        ("Shortfall", every!(Shortfall {
            Shortfall::Characters => Shortfall::Characters, Shortfall::Equipment => Shortfall::Equipment, Shortfall::Protection => Shortfall::Protection,
            Shortfall::Plan => Shortfall::Plan, Shortfall::Route => Shortfall::Route, Shortfall::SearchLimit => Shortfall::SearchLimit,
            Shortfall::Request => Shortfall::Request,
        })),
        ("ClassGap", every!(JobGap {
            JobGap::UnknownClass => JobGap::UnknownClass, JobGap::NoClassSkills => JobGap::NoClassSkills, JobGap::TooManySkills => JobGap::TooManySkills,
            JobGap::RepeatedSkill(_) => JobGap::RepeatedSkill(text()), JobGap::NotAnOption(_) => JobGap::NotAnOption(text()),
            JobGap::UnlockNotConfirmed(_) => JobGap::UnlockNotConfirmed(text()),
        })),
        ("Outcome", {
            let setting = Setting { value: 0, basis: Basis::Confirmed };
            every!(Fate {
                Fate::Selected { .. } => Fate::Selected { position: 0, standing: Standing::Confirmed, uncap: setting, level: None, skill_level: None, limits: vec![], weapon_skills: vec![], worth: None },
                Fate::NotChosen => Fate::NotChosen, Fate::NotShortlisted => Fate::NotShortlisted, Fate::SpareSummon => Fate::SpareSummon,
                Fate::OtherElement => Fate::OtherElement, Fate::NoCurrentProfile { .. } => Fate::NoCurrentProfile { gaps: vec![] },
                Fate::Unusable { .. } => Fate::Unusable { why: Unusable::SkillsNotStated },
            })
        }),
        ("Standing", every!(Standing {
            Standing::Confirmed => Standing::Confirmed, Standing::Lowered => Standing::Lowered, Standing::Assumed => Standing::Assumed,
            Standing::Unresolved => Standing::Unresolved, Standing::Upgrade => Standing::Upgrade,
        })),
        ("Unlock", every!(Unlock { Unlock::Confirmed => Unlock::Confirmed, Unlock::NotConfirmed => Unlock::NotConfirmed })),
        ("Place", every!(Place { Place::Character => Place::Character, Place::Weapon => Place::Weapon, Place::Summon => Place::Summon, Place::SubAura => Place::SubAura })),
        ("Open", every!(Open { Open::NothingLeft => Open::NothingLeft, Open::NoneHelps => Open::NoneHelps })),
        ("EquipRule", every!(EquipRule {
            EquipRule::Ultima => EquipRule::Ultima, EquipRule::Celestial => EquipRule::Celestial, EquipRule::Destroyer => EquipRule::Destroyer,
            EquipRule::Bahamut => EquipRule::Bahamut, EquipRule::Hollowsky => EquipRule::Hollowsky,
            EquipRule::OpusDraconic => EquipRule::OpusDraconic, EquipRule::ProvenanceDraconic => EquipRule::ProvenanceDraconic,
        })),
        ("Origin", every!(Origin { Origin::Borrowed => Origin::Borrowed })),
        ("Basis", every!(Basis<u32> {
            Basis::Confirmed => Basis::Confirmed, Basis::Assumed { .. } => Basis::Assumed { unverified: None }, Basis::Upgrade { .. } => Basis::Upgrade { from: 0 },
            Basis::Lowered { .. } => Basis::Lowered { from: 0 },
        })),
        ("SkillBasis", every!(SkillBasis {
            SkillBasis::Confirmed => SkillBasis::Confirmed, SkillBasis::Assumed => SkillBasis::Assumed, SkillBasis::LeftOut => SkillBasis::LeftOut,
        })),
        ("Verdict", every!(Verdict {
            Verdict::NoTeam => Verdict::NoTeam, Verdict::OtherStrategy => Verdict::OtherStrategy, Verdict::Weaker => Verdict::Weaker,
            Verdict::Same => Verdict::Same, Verdict::Stronger => Verdict::Stronger,
        })),
        ("Drawback", every!(Drawback {
            Drawback::CopyDrawbackNotStated => Drawback::CopyDrawbackNotStated, Drawback::CostNotEvaluated => Drawback::CostNotEvaluated,
        })),
        ("Criterion", every!(Criterion {
            Criterion::RaidRoutes => Criterion::RaidRoutes, Criterion::RaidHits => Criterion::RaidHits, Criterion::RaidChecks => Criterion::RaidChecks,
            Criterion::PlanAssist => Criterion::PlanAssist, Criterion::Contributors => Criterion::Contributors, Criterion::PlanSupport => Criterion::PlanSupport,
            Criterion::ProtectionAndHealing => Criterion::ProtectionAndHealing, Criterion::PlanDepth => Criterion::PlanDepth,
            Criterion::PlanResource => Criterion::PlanResource, Criterion::Attack => Criterion::Attack, Criterion::Hp => Criterion::Hp,
            Criterion::FlatHp => Criterion::FlatHp,
        })),
        ("Limit", every!(Limit {
            Limit::TranscendenceNotSupported => Limit::TranscendenceNotSupported, Limit::TranscendenceUnknown => Limit::TranscendenceUnknown,
            Limit::TranscendenceLeftOut => Limit::TranscendenceLeftOut, Limit::AnkletSkillLeftOut => Limit::AnkletSkillLeftOut, Limit::SkillLeftOut => Limit::SkillLeftOut, Limit::SkillsAssumed => Limit::SkillsAssumed,
            Limit::LevelNotStated => Limit::LevelNotStated, Limit::PlusMarksNotModelled => Limit::PlusMarksNotModelled,
            Limit::AwakeningNotModelled => Limit::AwakeningNotModelled, Limit::ExtrasNotModelled => Limit::ExtrasNotModelled,
        })),
        ("Gap", every!(Gap {
            Gap::Unconfirmed(_) => Gap::Unconfirmed(Field::Uncap), Gap::NoValuesAtUncap(_) => Gap::NoValuesAtUncap(0),
            Gap::NoValuesAtLevel(_) => Gap::NoValuesAtLevel(0), Gap::LevelCapUnknown(_) => Gap::LevelCapUnknown(0),
            Gap::UncapUnknownAtLevel(_) => Gap::UncapUnknownAtLevel(0), Gap::NoValuesAtSkillLevel(_) => Gap::NoValuesAtSkillLevel(0),
        })),
        ("Unusable", every!(Unusable {
            Unusable::SkillsNotStated => Unusable::SkillsNotStated, Unusable::Unsupported(_) => Unusable::Unsupported(vec![]),
            Unusable::Contradictory(_) => Unusable::Contradictory(vec![]), Unusable::Withheld(_) => Unusable::Withheld(vec![]),
        })),
        ("Unsupported", every!(Unsupported {
            U::Rarity => U::Rarity, U::Element => U::Element, U::Transcended => U::Transcended, U::OnlyTranscendedValues => U::OnlyTranscendedValues,
            U::Series(_) => U::Series(text()), U::SelectableSkills => U::SelectableSkills, U::UnreadSkills => U::UnreadSkills,
            U::NoReadableSkill => U::NoReadableSkill, U::SkillCondition => U::SkillCondition, U::NoAttack => U::NoAttack,
            U::MissingFromFacts => U::MissingFromFacts, U::StatedSkills(_) => U::StatedSkills(vec![]),
        })),
        ("SkillGap", every!(SkillGap {
            SkillGap::NotStated(_) => SkillGap::NotStated(0), SkillGap::Unknown(_) => SkillGap::Unknown(0), SkillGap::NoValues(_) => SkillGap::NoValues(0),
        })),
        ("Blocker", every!(Blocker {
            Blocker::UidOutOfRange => Blocker::UidOutOfRange, Blocker::DuplicateCopy => Blocker::DuplicateCopy,
            Blocker::MissingFromInventoryCatalog => Blocker::MissingFromInventoryCatalog, Blocker::MissingFromEngineCatalog => Blocker::MissingFromEngineCatalog,
            Blocker::NotRegisterable => Blocker::NotRegisterable, Blocker::UnsupportedCatalogMaximum => Blocker::UnsupportedCatalogMaximum,
            Blocker::Conflict(_) => Blocker::Conflict(Field::Uncap), Blocker::IncompleteTranscendence => Blocker::IncompleteTranscendence,
            Blocker::UnsupportedSkillSp => Blocker::UnsupportedSkillSp, Blocker::UnresolvedWeaponOptions(_) => Blocker::UnresolvedWeaponOptions(vec![]),
        })),
        ("Field", every!(Field {
            Field::Uncap => Field::Uncap, Field::Transcendence => Field::Transcendence, Field::Level => Field::Level,
            Field::SkillLevel => Field::SkillLevel, Field::Plus => Field::Plus,
        })),
    ])
}
