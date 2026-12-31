//! Recommendations from what a player owns, without an interface.
//!
//! Inventory snapshot -> neutral resolution -> progression policy -> the shared search. Only
//! resolved copies reach the search: there is no sample collection and no catalog maximum to
//! fall back on. What the Inventory doesn't record comes with the request. See docs/p5-contract.md.

use super::assumptions::{AbilityGap, Asset, Assets, Basis, Gap, JobGap, Limit, Mechanics, Profile, Rules, Setting, State, Unsupported, WeaponSkill};
use super::aura::Aura;
use super::lending::{lending, Lending, RIVALS};
use super::weapon_stages::{Skills, NO_KEY};
use super::evaluation::SourceKind;
use super::runtime::Candidate;
use super::worth::{drawbacks, Change, Drawback, Finished, Judged, ToolChange, Verdict};
use super::*;
use crate::inventory::{Kind, Snapshot};
use std::cmp::Reverse;

pub mod automatic;
pub mod reply;
#[cfg(test)]
pub(super) mod tests;

/// Which state of a copy may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progression {
    /// Only what the player has, as far as SIERO knows.
    Current,
    /// The highest supported state of each owned copy. What that takes is marked per copy.
    Obtainable,
}

/// The summon a friend lends. Nothing here says that a friend really offers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Support {
    pub id: String,
    pub uncap: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub raid: String,
    pub plan: Plan,
    pub progression: Progression,
    /// Class packages to compare, at most four.
    pub jobs: Vec<Job>,
    /// Class skills the player confirmed as unlocked, as the engine's source keys.
    pub unlocked: BTreeSet<String>,
    /// Whether the two sub aura slots are open on this account.
    pub sub_aura_slots: bool,
    pub support: Option<Support>,
    /// Copies the grid has to contain besides the main hand.
    #[serde(default)]
    pub required_weapons: Vec<u32>,
    /// The skills of weapons with selectable ones, by copy. Supported ones are assumed for the rest.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weapon_skills: BTreeMap<u32, Skills>,
}

/// What a result was made from. Equal identities give equal results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Identity {
    pub inventory_revision: i64,
    /// The revision can repeat after a backup is put back. This covers the copies themselves.
    pub inventory_content: String,
    pub policy: &'static str,
    /// The build stamp. It doesn't verify the file.
    pub catalog_built_at: String,
    pub facts_version: u32,
    /// The whole request as JSON.
    pub request: String,
}

/// What is known about the state a selected copy is used in.
///
/// In order of preference between copies with the same values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Confirmed,
    /// Below what the player has, because SIERO can't evaluate the transcended state.
    Lowered,
    /// The player's state as assumed. At least one value isn't confirmed, which includes whether
    /// the copy is transcended.
    Assumed,
    /// The current state couldn't be established. This is no evidence that an upgrade is needed.
    Unresolved,
    /// Above a value the player confirmed. `PieceWorth::upgrade` says whether the team needs it.
    Upgrade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// `position` counts within the build's characters, weapons or summons.
    Selected { position: usize, standing: Standing },
    /// Given to the search, which chose something else or left it out of its own shortlist.
    NotChosen,
    /// Usable, and left out before the search to keep it small.
    NotShortlisted,
    /// The search takes one copy of each summon.
    SpareSummon,
    /// A character of another element, or a weapon of another element that isn't known to do the same for
    /// this one. Summons never have it.
    OtherElement,
    /// Only a higher state is supported, and the request asked for current ones.
    NoCurrentProfile,
    /// The asset's state has the reasons.
    Unusable,
}

#[derive(Debug, Serialize)]
pub struct Reviewed {
    pub asset: Asset,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Serialize)]
pub struct Borrowed {
    #[serde(flatten)]
    pub support: Support,
    pub name: String,
    /// What is known about whether a friend can lend it.
    pub lending: Lending,
    pub aura: Aura,
}

#[derive(Debug, Serialize)]
pub struct Recommendation {
    pub identity: Identity,
    pub element: Element,
    pub build: Build,
    pub support: Borrowed,
    pub open_places: Vec<OpenPlaces>,
    /// Usable weapons that can't join this team, by copy.
    pub equip_limits: BTreeMap<u32, Vec<Taken>>,
    /// The selectable skills of the team's weapons, by copy, and how SIERO knows them.
    pub weapon_skills: BTreeMap<u32, Vec<WeaponSkill>>,
    /// What each selected weapon and own summon does for the team, by position. Empty if the
    /// team can't be judged again.
    pub worth: TeamWorth,
    /// What the search for this class package left out. Another team could be better.
    pub pruned: Pruned,
    /// Every registered copy, in kind and UID order.
    pub assets: Vec<Reviewed>,
    /// Packages that weren't compared, and why.
    pub refused_jobs: Vec<(String, Vec<JobGap>)>,
}

/// By position in the team. The friend's summon and the reserves aren't judged.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TeamWorth {
    pub characters: BTreeMap<usize, CharacterWorth>,
    pub weapons: BTreeMap<usize, PieceWorth>,
    pub summons: BTreeMap<usize, PieceWorth>,
}

/// What one selected piece does for the team, with everything else as it is.
#[derive(Debug, Clone, Serialize)]
pub struct PieceWorth {
    /// With an empty place. Missing for the main weapon and the main summon.
    pub without: Option<Judged>,
    /// The request requires this copy, so nothing may take its place. `without` and
    /// `if_not_required` then say what would hold without that.
    pub required: bool,
    /// Copies the player can use instead right away. Empty if this one is `required`.
    pub alternatives: Vec<Alternative>,
    /// The same if it weren't `required`. Otherwise empty.
    pub if_not_required: Vec<Alternative>,
    /// What this piece does that isn't in the numbers. The comparisons are incomplete then.
    pub drawbacks: Vec<Drawback>,
    /// Other owned items that could go there. All of them were compared.
    pub compared: usize,
    /// Other owned items that an equip limit keeps out while the rest of the team stays.
    pub kept_out: usize,
    /// The weapons of the team those limits are about.
    pub equip_limit: Vec<Taken>,
    pub upgrade: Option<UpgradeWorth>,
}

/// Other owned characters for one front place.
#[derive(Debug, Clone, Serialize)]
pub struct CharacterWorth {
    pub alternatives: Vec<Alternative>,
    /// Everyone who could stand there. All of them were compared. Reserves of the team weren't.
    pub compared: usize,
    /// Other versions of characters who are in the team.
    pub kept_out: usize,
}

/// An owned copy outside the team.
#[derive(Debug, Clone, Serialize)]
pub struct Alternative {
    pub uid: String,
    pub item_id: String,
    pub name: String,
    /// The state it was judged in, as for a selected copy.
    pub standing: Standing,
    pub uncap: Setting<u32>,
    pub level: Option<Setting<u32>>,
    pub skill_level: Option<Setting<u32>>,
    pub limits: Vec<Limit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub weapon_skills: Vec<WeaponSkill>,
    /// Only for characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<ToolChange>,
    /// As in `PieceWorth`, for this copy.
    pub drawbacks: Vec<Drawback>,
    #[serde(flatten)]
    pub judged: Judged,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpgradeWorth {
    /// Whether the team counts it already. The rest then says what the copy does as it is now, and
    /// otherwise what its highest supported state would do.
    pub counted: bool,
    /// What the player confirmed, and what it takes. Where nothing is confirmed, both have the assumed value.
    pub from: Stage,
    pub to: Stage,
    pub result: Option<Verdict>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strategy: Option<&'static str>,
    pub change: Option<Change>,
    /// Why the copy can't be evaluated as it is now.
    pub gaps: Vec<Gap>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Stage {
    pub uncap: u32,
    pub level: Option<u32>,
    pub skill_level: Option<u32>,
}

/// Places the team leaves empty. The main weapon, the main summon and the front line are always
/// filled. Sub aura slots are a setting of the account, and only count if the player said that they
/// are open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenPlaces {
    pub kind: Place,
    pub count: usize,
    pub why: Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place { Character, Weapon, Summon, SubAura }

impl Place {
    /// What goes there.
    pub fn takes(self) -> Kind {
        match self { Self::Character => Kind::Character, Self::Weapon => Kind::Weapon, Self::Summon | Self::SubAura => Kind::Summon }
    }
}

/// A weapon of the team that keeps another copy out. It says nothing about which of them is worth more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Taken {
    pub rule: EquipRule,
    /// The copy in the team.
    #[serde(serialize_with = "as_text")]
    pub uid: u32,
}
fn as_text<S: serde::Serializer>(uid: &u32, s: S) -> std::result::Result<S::Ok, S::Error> { s.collect_str(uid) }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Open {
    /// Every usable copy is in the team, or an equip limit keeps it out.
    NothingLeft,
    /// Usable copies are left that no equip limit keeps out. None that was compared can join and improves the team.
    NoneHelps,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    UnsupportedEncounter,
    NoClassGiven,
    TooManyClasses,
    Classes(Vec<(String, Vec<JobGap>)>),
    NoSupportGiven,
    UnknownSupport,
    SupportUnsupported(Vec<Unsupported>),
    /// Reviewed values exist for these uncaps only.
    SupportUncap(Vec<u32>),
    SupportElement,
    /// No main aura effect is verified for this summon.
    SupportAura,
    /// The game doesn't let players set this summon as support.
    SupportNotAllowed,
    /// This copy isn't usable, isn't owned or is listed twice.
    RequiredWeapon(u32),
    /// Skills were stated for a copy that isn't owned or whose skills SIERO can't take from a request.
    WeaponSkills(u32),
    /// Characters count once per name, because two versions can't be in one party.
    TooFew { kind: Kind, usable: usize, needed: usize },
    NoMainSummon,
    /// Nothing the player owns works for any class package, whatever the search left out.
    NoTeam(Vec<Attempt>),
    /// No team was found, but the search left options out that could have worked. This doesn't
    /// show that anything is missing from the Inventory.
    SearchLimited(Vec<Attempt>),
}

/// A class package that gave no team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attempt {
    pub class: String,
    pub why: Shortfall,
    /// The engine's own sentence, for diagnostics.
    pub text: String,
}

/// No team, and why. Nothing is filled in to reach one.
#[derive(Debug, Serialize)]
pub struct Refusal {
    pub identity: Identity,
    pub reason: Reason,
    /// Outcomes before the search: nothing is `Selected`.
    pub assets: Vec<Reviewed>,
}

/// Identifies what a request would be answered from, without answering it.
pub fn identity(rules: &Rules, snapshot: &Snapshot, request: &Request) -> Result<Identity> {
    Ok(identify(&rules.resolve_with(rules.catalog.resolve(snapshot), &request.weapon_skills)?, request))
}

fn identify(assets: &Assets, request: &Request) -> Identity {
    // FNV-1a over the copies in their resolved order. It detects a change and proves nothing else.
    let mut content = 0xcbf2_9ce4_8422_2325u64;
    for a in &assets.assets {
        for byte in format!("{:?}", a.candidate).bytes() {
            content = (content ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    Identity {
        inventory_revision: assets.inventory_revision,
        inventory_content: format!("{content:016x}"),
        policy: assets.policy,
        catalog_built_at: assets.catalog_built_at.clone(),
        facts_version: assets.facts_version,
        request: serde_json::to_string(request).unwrap_or_default(),
    }
}

/// The profile this request may use.
fn usable(state: &State, progression: Progression) -> Option<(&Profile, Standing)> {
    let State::Resolved { current, potential, .. } = state else { return None };
    if let (Progression::Obtainable, Some(p)) = (progression, potential) {
        let raised = [Some(p.uncap), p.level, p.skill_level].into_iter().flatten()
            .any(|s| matches!(s.basis, Basis::Upgrade { .. }));
        let lowered = p.limits.contains(&Limit::TranscendenceLeftOut);
        return Some((p, if raised { Standing::Upgrade } else if lowered { Standing::Lowered } else { Standing::Unresolved }));
    }
    let p = current.as_ref().ok()?;
    if p.limits.contains(&Limit::SkillsAssumed) { return Some((p, Standing::Assumed)); }
    let lowered = p.skill_level.is_some_and(|s| matches!(s.basis, Basis::Lowered { .. }));
    if lowered || p.limits.contains(&Limit::TranscendenceLeftOut) { return Some((p, Standing::Lowered)); }
    let confirmed = [Some(p.uncap), p.level, p.skill_level].into_iter().flatten()
        .all(|s| s.basis == Basis::Confirmed) && !p.limits.contains(&Limit::TranscendenceUnknown);
    Some((p, if confirmed { Standing::Confirmed } else { Standing::Assumed }))
}

/// Usable copies of the element, and what became of every asset.
#[derive(Default)]
struct Pool {
    /// Uncap and granted abilities.
    actors: BTreeMap<String, (u32, BTreeSet<String>)>,
    weapons: BTreeMap<u32, (CopyState, GridWeapon)>,
    configured: BTreeMap<u32, progression::Configured>,
    /// Weapons of another element. The main weapon gives the main character its element.
    sub_only: BTreeSet<u32>,
    /// Further ways to fill skills nobody stated, under a UID of their own, with the copy they stand for.
    variants: Vec<(u32, CopyState, GridWeapon, Skills)>,
    /// The skills each weapon counts with, and those of the variants.
    skills: BTreeMap<u32, Skills>,
    /// Weapons that count without one of their skills.
    partly: BTreeSet<u32>,
    /// Summons of another element.
    other_summons: BTreeSet<String>,
    summons: BTreeMap<String, Summon>,
    outcomes: Vec<Outcome>,
}

fn collect(rules: &Rules, assets: &Assets, element: Element, request: &Request) -> Pool {
    let progression = request.progression;
    let mut pool = Pool::default();
    let mut seen: BTreeSet<((&str, u32, u32), &Skills)> = BTreeSet::new();
    // One copy of each summon: the strongest main aura, then the most ATK. Copies with the same
    // values are worth the same, so take the readiest of those.
    let mut copies: BTreeMap<&str, BTreeMap<[i64; 2], Vec<Ready<i64>>>> = BTreeMap::new();
    for c in assets.assets.iter().filter(|a| a.candidate.kind == Kind::Summon) {
        if let Some((p, standing)) = usable(&c.state, progression) {
            let Mechanics::Summon { atk, main, .. } = &p.mechanics else { continue };
            let worth = [main.effects.iter().map(|b| (b.value * 100.) as i64).sum(), *atk as i64];
            copies.entry(&c.candidate.item_id).or_default().entry(worth).or_default().push((needs(Kind::Summon, p), standing, c.candidate.uid));
        }
    }
    let ready: BTreeMap<&str, i64> = copies.iter()
        .filter_map(|(id, by_worth)| by_worth.last_key_value().and_then(|(_, list)| Some((*id, list[readiest(list)?].2)))).collect();
    for a in &assets.assets {
        let c = &a.candidate;
        let own = rules.element(c.kind, &c.item_id) == Some(element);
        let outcome = match (&a.state, usable(&a.state, progression)) {
            // Any summon can join, and a weapon whose effects are known to reach every element.
            (State::Resolved { .. }, _) if !own && (c.kind == Kind::Character || (c.kind == Kind::Weapon && !rules.any_element(&c.item_id))) => Outcome::OtherElement,
            (State::Resolved { .. }, None) => Outcome::NoCurrentProfile,
            (State::Resolved { uid, .. }, Some((p, _))) => match &p.mechanics {
                Mechanics::Character { abilities, .. } => {
                    pool.actors.insert(c.item_id.clone(), (p.uncap.value, abilities.iter().cloned().collect()));
                    Outcome::NotChosen
                }
                Mechanics::Weapon(w) => {
                    if !own { pool.sub_only.insert(*uid); }
                    if p.limits.contains(&Limit::SkillLeftOut) { pool.partly.insert(*uid); }
                    let copy = |uid| CopyState { uid, id: c.item_id.clone(), uncap: p.uncap.value, skill_level: w.skill_level };
                    let mut add = |uid: u32, skills: Option<&Skills>| if let Some(skills) = skills {
                        pool.configured.extend(rules.configured(&c.item_id, skills, w.skill_level).map(|c| (uid, c)));
                        pool.skills.insert(uid, skills.clone());
                    };
                    match assets.assumed.get(uid) {
                        None => {
                            add(*uid, request.weapon_skills.get(uid));
                            pool.weapons.insert(*uid, (copy(*uid), w.clone()));
                        }
                        Some(options) => {
                            // What a copy of the same state is known to have needs no assumption. A second unstated copy
                            // like this one adds nothing either, because a team takes only one.
                            let required = request.required_weapons.contains(uid);
                            let same = (c.item_id.as_str(), p.uncap.value, w.skill_level);
                            let known: Vec<&Skills> = assets.assets.iter().filter(|a| a.candidate.item_id == c.item_id).filter_map(|a| {
                                let (State::Resolved { uid, .. }, Some((p, _))) = (&a.state, usable(&a.state, progression)) else { return None };
                                let Mechanics::Weapon(w) = &p.mechanics else { return None };
                                (same == (a.candidate.item_id.as_str(), p.uncap.value, w.skill_level)).then(|| request.weapon_skills.get(uid).filter(|_| !assets.assumed.contains_key(uid)))?
                            }).collect();
                            let covered = |option: &Skills| known.iter().any(|k| option.iter().all(|(slot, key)| key == NO_KEY || k.get(slot) == Some(key)));
                            let left: Vec<&Skills> = options.iter().filter(|o| required || (!covered(o) && !seen.contains(&(same, *o)))).collect();
                            if !required { seen.extend(left.iter().map(|o| (same, *o))); }
                            for (n, option) in left.iter().enumerate() {
                                let state = rules.assumed_state(c, option);
                                let Some((Profile { mechanics: Mechanics::Weapon(w), .. }, _)) = usable(&state, progression) else { continue };
                                if n == 0 {
                                    add(*uid, Some(option));
                                    pool.weapons.insert(*uid, (copy(*uid), w.clone()));
                                } else {
                                    pool.variants.push((*uid, copy(*uid), w.clone(), (*option).clone()));
                                }
                            }
                        }
                    }
                    Outcome::NotChosen
                }
                Mechanics::Summon { .. } if ready[c.item_id.as_str()] != c.uid => Outcome::SpareSummon,
                Mechanics::Summon { atk, main, sub } => {
                    if !own { pool.other_summons.insert(c.item_id.clone()); }
                    let name = rules.summon_name(&c.item_id).unwrap_or_default().to_string();
                    pool.summons.insert(c.item_id.clone(), Summon {
                        name, stage: p.uncap.value, atk: *atk, main: main.effects.clone(), sub: sub.effects.clone(),
                    });
                    Outcome::NotChosen
                }
            },
            _ => Outcome::Unusable,
        };
        pool.outcomes.push(outcome);
    }
    // They exclude each other and give the same at the same uncap, so the higher one is all a team can use.
    if let [Some(a), Some(b)] = RIVALS.map(|id| pool.summons.get(id).map(|s| s.stage)) {
        pool.summons.remove(RIVALS[usize::from(a >= b)]);
    }
    pool
}

fn best(list: &[Bonus], element: Element, stat: &str) -> i64 {
    list.iter().filter(|b| b.stat == stat && engine::applies_to_element(b, element))
        .map(|b| (b.value * 100.) as i64).max().unwrap_or(0)
}

/// Main summons that no other one matches in everything. ATK and HP auras add to different
/// totals, so they are never weighed against each other here. Boosts to weapon skills can switch
/// skills on, so only equal ones are compared.
fn distinct_mains(summons: &BTreeMap<String, Summon>, element: Element) -> Vec<&String> {
    type Effects = BTreeMap<(String, String, String), f64>;
    let effects = |s: &Summon, boosts: bool| {
        let mut sums = Effects::new();
        for b in s.main.iter().filter(|b| (b.stat == "aura_boost") == boosts && engine::applies_to_element(b, element)) {
            let condition = b.condition.as_deref().unwrap_or("").split(';').filter(|p| !p.starts_with("element:")).collect::<Vec<_>>().join(";");
            *sums.entry((b.stat.clone(), b.group.clone(), condition)).or_insert(0.) += b.value;
        }
        sums
    };
    let valid = |s: &Summon| s.main.iter().any(|b| matches!(b.stat.as_str(), "atk" | "aura_boost") && b.value > 0. && engine::applies_to_element(b, element));
    let all: Vec<_> = summons.iter().filter(|(_, s)| valid(s)).map(|(id, s)| (id, s.atk, effects(s, true), effects(s, false))).collect();
    let covers = |a: &(&String, f64, Effects, Effects), b: &(&String, f64, Effects, Effects)| {
        a.1 >= b.1 && a.2 == b.2 && a.3.keys().chain(b.3.keys()).all(|k| a.3.get(k).unwrap_or(&0.) >= b.3.get(k).unwrap_or(&0.))
    };
    all.iter().filter(|b| !all.iter().any(|a| a.0 != b.0 && covers(a, b) && (!covers(b, a) || a.0 < b.0))).map(|m| m.0).collect()
}

/// Every distinct main summon, with the stat subs and aura candidates that go with it. The subs
/// are bounded, so another choice could be better. The strongest boost to weapon skills can switch
/// skills on. It is always among the aura candidates while those slots are open.
fn shortlist(summons: &BTreeMap<String, Summon>, element: Element, aura_slots: bool) -> std::result::Result<BTreeMap<String, [Vec<String>; 2]>, Reason> {
    if summons.is_empty() { return Err(Reason::TooFew { kind: Kind::Summon, usable: 0, needed: 1 }); }
    let mains = distinct_mains(summons, element);
    if mains.is_empty() { return Err(Reason::NoMainSummon); }
    let beside = Beside::new(summons, element, aura_slots);
    Ok(mains.into_iter().map(|main| (main.clone(), beside.subs(main, |_| true))).collect())
}

/// What a sub summon boosts: normal and Omega weapon skills.
fn boosts(s: &Summon, element: Element) -> [f64; 2] {
    SUB_BOOSTS.map(|group| s.sub.iter()
        .filter(|b| b.stat == "aura_boost" && b.group == group && engine::applies_to_element(b, element))
        .map(|b| b.value).fold(0., f64::max))
}

/// For every main summon, the subs that go with it if none may boost weapon skills by more than a
/// given amount, for each amount that makes a difference. The weakest come first.
fn weaker_subs(summons: &BTreeMap<String, Summon>, listed: &BTreeMap<String, [Vec<String>; 2]>, element: Element, aura_slots: bool)
    -> BTreeMap<String, Vec<[Vec<String>; 2]>>
{
    let steps = [0, 1].map(|group| {
        let mut all: Vec<f64> = summons.values().map(|s| boosts(s, element)[group]).chain([0.]).collect();
        all.sort_by(f64::total_cmp);
        all.dedup();
        all
    });
    let beside = Beside::new(summons, element, aura_slots);
    listed.iter().map(|(main, all)| {
        let mut found: Vec<[Vec<String>; 2]> = Vec::new();
        for normal in &steps[0] { for omega in &steps[1] {
            let subs = beside.subs(main, |[n, o]| n <= *normal && o <= *omega);
            if subs != *all && !found.contains(&subs) { found.push(subs); }
        } }
        (main.clone(), found)
    }).collect()
}

/// What an aura slot can be filled for.
const AURA_KINDS: [(&str, &str); 5] = [("aura_boost", "normal"), ("aura_boost", "omega"), ("advantage", ""), ("hp", ""), ("damage_cap", "")];

/// The summons that can go beside a main one, by ATK, with what decides who does.
struct Beside<'a> {
    summons: Vec<(&'a String, [i64; 5], [f64; 2])>,
    aura_slots: bool,
}

impl<'a> Beside<'a> {
    fn new(summons: &'a BTreeMap<String, Summon>, element: Element, aura_slots: bool) -> Self {
        let mut all: Vec<_> = summons.iter().collect();
        all.sort_by_key(|(id, s)| (Reverse(s.atk as i64), id.as_str()));
        let worth = |s: &Summon| AURA_KINDS.map(|(stat, group)| s.sub.iter()
            .filter(|b| b.stat == stat && (group.is_empty() || b.group == group) && engine::applies_to_element(b, element))
            .map(|b| (b.value * 100.) as i64).max().unwrap_or(0));
        Self { summons: all.into_iter().map(|(id, s)| (id, worth(s), boosts(s, element))).collect(), aura_slots }
    }

    /// The stat subs and aura candidates, from those whose boosts to weapon skills `may` be used. Stat slots are filled
    /// first, and stay open if there aren't enough.
    fn subs(&self, main: &String, may: impl Fn([f64; 2]) -> bool) -> [Vec<String>; 2] {
        let mut left = self.summons.iter().filter(|(id, _, boosts)| *id != main && may(*boosts));
        let stat_subs: Vec<_> = left.by_ref().take(4).collect();
        let mut auras: Vec<&String> = Vec::new();
        if self.aura_slots {
            let mut left: Vec<_> = left.collect();
            let mut take = |kind: usize, more_than: i64| {
                // The first of the strongest, which has the most ATK.
                let Some(at) = (0..left.len()).max_by_key(|n| (left[*n].1[kind], Reverse(*n))).filter(|n| left[*n].1[kind] > more_than) else { return };
                auras.push(left.remove(at).0);
            };
            for kind in 0..3 { take(kind, stat_subs.iter().map(|s| s.1[kind]).max().unwrap_or(0)); }
            // One more HP aura than caps, because the strongest of a kind may already sit in a stat slot.
            // A summon that adds nothing readable isn't a reason to fill the slot.
            for kind in [3, 4, 3] { take(kind, 0); }
        }
        [stat_subs.into_iter().map(|s| s.0.clone()).collect(), auras.into_iter().cloned().collect()]
    }
}

/// Reserves worth asking for: the strongest passives, three at most. Everyone else can only fill
/// a place, which is decided per front line. The flag says whether a passive was left out.
fn bench(actors: &BTreeMap<String, Actor>, element: Element) -> (BTreeMap<String, u32>, bool) {
    let passive = |a: &Actor| a.skills.iter().map(|s| {
        let own = |f: &String| Some(f.as_str()) == engine::omega_family(element) || engine::normal_families(element).contains(&f.as_str());
        s.starting_bar + if s.families.iter().any(own) { s.family_passive } else { 0 }
    }).max().unwrap_or(0);
    let mut order: Vec<_> = actors.iter().filter(|(_, a)| passive(a) > 0).collect();
    order.sort_by_key(|(id, a)| (Reverse(passive(a)), a.skills.len(), id.as_str()));
    let left_out = order.len() > 3;
    (order.into_iter().take(3).map(|(id, a)| (id.clone(), a.uncap)).collect(), left_out)
}

fn borrow(rules: &Rules, wanted: Option<&Support>, element: Element) -> std::result::Result<(Borrowed, Summon), Reason> {
    let wanted = wanted.ok_or(Reason::NoSupportGiven)?;
    let name = rules.summon_name(&wanted.id).ok_or(Reason::UnknownSupport)?;
    let lending = lending(&wanted.id);
    if lending == Lending::Never { return Err(Reason::SupportNotAllowed); }
    let main = rules.support(&wanted.id, wanted.uncap).map_err(Reason::SupportUnsupported)?;
    if rules.element(Kind::Summon, &wanted.id) != Some(element) { return Err(Reason::SupportElement); }
    let main = main.map_err(Reason::SupportUncap)?;
    if best(&main.effects, element, "atk") + best(&main.effects, element, "aura_boost") == 0 { return Err(Reason::SupportAura); }
    Ok((
        Borrowed { support: wanted.clone(), name: name.into(), lending, aura: main.clone() },
        // It lends its aura and nothing else.
        Summon { name: name.into(), stage: wanted.uncap, atk: 0., main: main.effects, sub: vec![] },
    ))
}

/// Everything the search is given, except the class.
struct Prepared {
    catalog: Catalog,
    inventory: Inventory,
    support: Borrowed,
    jobs: Vec<Job>,
    refused: Vec<(String, Vec<JobGap>)>,
    reserves_pruned: bool,
}

type Packages = (Vec<Job>, Vec<(String, Vec<JobGap>)>);

/// The class packages the player confirmed, and those that can't be used.
fn packages(rules: &Rules, request: &Request) -> std::result::Result<Packages, Reason> {
    if request.jobs.is_empty() { return Err(Reason::NoClassGiven); }
    if request.jobs.len() > 4 { return Err(Reason::TooManyClasses); }
    let (mut jobs, mut refused) = (Vec::new(), Vec::new());
    for job in &request.jobs {
        match rules.job(&job.id, &job.skills, &request.unlocked) {
            Ok(job) => jobs.push(job),
            Err(why) => refused.push((job.id.clone(), why)),
        }
    }
    if jobs.is_empty() { return Err(Reason::Classes(refused)); }
    Ok((jobs, refused))
}

fn prepare(rules: &Rules, pool: &mut Pool, element: Element, request: &Request, (jobs, refused): Packages) -> std::result::Result<Prepared, Reason> {
    let (support, borrowed) = borrow(rules, request.support.as_ref(), element)?;
    for (n, uid) in request.required_weapons.iter().enumerate() {
        if !pool.weapons.contains_key(uid) || request.required_weapons[..n].contains(uid) || n == 9 {
            return Err(Reason::RequiredWeapon(*uid));
        }
    }
    // Equip limits hold for required weapons too.
    for (n, uid) in request.required_weapons.iter().enumerate() {
        if request.required_weapons[..n].iter().any(|other| exclude_each_other(&pool.weapons[other].1, &pool.weapons[uid].1)) {
            return Err(Reason::RequiredWeapon(*uid));
        }
    }
    let mut weapons = most_together(pool.weapons.values().map(|w| &w.1));
    // Only a weapon of the team's element can be the main weapon.
    if pool.sub_only.len() == pool.weapons.len() { weapons = 0; }
    let names = rules.scoped_facts(&request.raid, std::iter::empty(), &pool.actors).actors
        .into_values().map(|a| a.name).collect::<BTreeSet<_>>().len();
    for (kind, usable, needed) in [(Kind::Character, names, 3), (Kind::Weapon, weapons, 1)] {
        if usable < needed { return Err(Reason::TooFew { kind, usable, needed }); }
    }
    let subs = shortlist(&pool.summons, element, request.sub_aura_slots)?;
    let weaker_subs = if pool.weapons.values().any(|(_, w)| boosts_can_decide(w)) {
        weaker_subs(&pool.summons, &subs, element, request.sub_aura_slots)
    } else { BTreeMap::new() };

    let own_summons: BTreeMap<_, _> = pool.summons.iter().filter(|(id, _)| !pool.other_summons.contains(*id)).map(|(id, s)| (id.clone(), s.clone())).collect();
    let own_subs = if own_summons.len() == pool.summons.len() { None } else {
        shortlist(&own_summons, element, request.sub_aura_slots).ok().map(|own| {
            let weaker = if weaker_subs.is_empty() { BTreeMap::new() } else { self::weaker_subs(&own_summons, &own, element, request.sub_aura_slots) };
            (own, weaker)
        })
    };

    // Scope the facts to what the profiles grant. The stage check then compares the player's
    // stage with itself, and no ability beyond the profile is left to find.
    let facts = rules.scoped_facts(&request.raid, jobs.iter().map(|j| j.id.as_str()), &pool.actors);
    let (reserves, reserves_pruned) = bench(&facts.actors, element);
    // An open place is a weapon without anything. The search takes one where no other weapon is left,
    // or where each of them would take away more than it gives.
    let costly = pool.weapons.values().filter(|(_, w)| !penalties(w).is_empty() || stops_bar(w)).count();
    let open = (10usize.saturating_sub(weapons) + costly).min(9);
    let open: Vec<u32> = (0..=u32::MAX).rev().filter(|uid| !pool.weapons.contains_key(uid)).take(open).collect();
    for uid in open {
        let nothing = GridWeapon {
            id: String::new(), name: String::new(), weapon_type: "none".into(), atk: 0., skill_level: 0, series: None,
            ..pool.weapons.values().next().expect("one weapon").1.without_skills()
        };
        pool.weapons.insert(uid, (CopyState { uid, id: String::new(), uncap: 0, skill_level: 0 }, nothing));
    }
    let mut variants = Vec::new();
    let mut variant_of = BTreeMap::new();
    let mut resolved = BTreeMap::new();
    let free: Vec<u32> = (0..=u32::MAX).rev().filter(|uid| !pool.weapons.contains_key(uid)).take(pool.variants.len()).collect();
    for (uid, (of, copy, w, skills)) in free.into_iter().zip(std::mem::take(&mut pool.variants)) {
        pool.configured.extend(rules.configured(&copy.id, &skills, copy.skill_level).map(|c| (uid, c)));
        pool.skills.insert(uid, skills);
        if pool.sub_only.contains(&of) { pool.sub_only.insert(uid); }
        variants.push(CopyState { uid, ..copy });
        variant_of.insert(uid, of);
        resolved.insert(uid, w);
    }
    let inventory = Inventory {
        front: facts.actors.iter().map(|(id, a)| (id.clone(), a.uncap)).collect(),
        reserves,
        jobs: vec![],
        weapons: pool.weapons.values().map(|(copy, _)| copy.clone()).collect(),
        locked_subs: request.required_weapons.clone(),
        summons: pool.summons.iter().map(|(id, s)| (id.clone(), s.stage)).collect(),
        mains: subs.keys().cloned().collect(),
        fixed_subs: vec![],
        sub_options: vec![],
        support: support.support.id.clone(),
        support_stage: support.support.uncap,
    };
    let mut catalog = Catalog {
        element, facts,
        // Both stay empty of anything the player doesn't own.
        weapons: BTreeMap::new(),
        summons: std::mem::take(&mut pool.summons),
        resolved: std::mem::take(&mut pool.weapons).into_iter().map(|(uid, (_, w))| (uid, w)).chain(resolved).collect(),
        variants,
        variant_of,
        borrowed: Some(borrowed),
        specialties: inventory.front.keys().filter_map(|id| Some((id.clone(), rules.specialties.get(id)?.clone()))).collect(),
        races: inventory.front.keys().filter_map(|id| Some((id.clone(), rules.races.get(id)?.clone()))).collect(),
        configured: std::mem::take(&mut pool.configured),
        sub_only: std::mem::take(&mut pool.sub_only),
        partly: std::mem::take(&mut pool.partly),
        personal: true,
        swaps: true,
        subs,
        weaker_subs,
        own_subs,
        most_boosts: ([0.; 2], true),
        least_boosts: [0.; 2],
        quick: false,
        // Only the chosen team is explained.
        explain: false,
    };
    catalog.measure_subs();
    Ok(Prepared { catalog, inventory, support, jobs, refused, reserves_pruned })
}

impl Catalog {
    /// The strongest and the weakest boosts to weapon skills that the listed subs leave.
    pub(super) fn measure_subs(&mut self) {
        let most = self.sub_boosts(self.summons.keys().map(String::as_str));
        let reached = self.subs.values().all(|lists| self.sub_boosts(lists.iter().flatten().map(String::as_str)) == most);
        self.most_boosts = (most, reached);
        let left = |[stat, _]: &[Vec<String>; 2]| self.sub_boosts(stat.iter().map(String::as_str));
        self.least_boosts = self.subs.values().chain(self.weaker_subs.values().flatten()).map(left)
            .min_by(|a, b| a.iter().sum::<f64>().total_cmp(&b.iter().sum())).unwrap_or(most);
    }
}

/// What a copy still needs in one respect: at least and at most this many levels or stars.
type Need = (u32, u32);

/// Outstanding uncap, level and skill level of a profile. A value nobody confirmed stays a range,
/// narrowed by the highest level its confirmed uncap allows.
fn needs(kind: Kind, p: &Profile) -> [Need; 3] {
    let stars = match p.uncap.basis { Basis::Upgrade { from } => Some(from), _ => None };
    let of = |s: Option<Setting<u32>>, most: Option<u32>| s.map_or((0, 0), |s| match s.basis {
        Basis::Confirmed | Basis::Lowered { .. } => (0, 0),
        Basis::Upgrade { from } => (s.value - from.min(s.value), s.value - from.min(s.value)),
        Basis::Assumed { .. } => (s.value - most.unwrap_or(s.value).min(s.value), s.value),
    });
    [
        of(Some(p.uncap), None),
        of(p.level, stars.and_then(|n| assumptions::level_bound(kind, n))),
        of(p.skill_level, stars.map(engine::skill_level_for_uncap)),
    ]
}

/// A copy among others that are worth the same to the search.
type Ready<Id> = ([Need; 3], Standing, Id);

/// The first copy to use: one that no other certainly undercuts. Stars, levels and skill levels
/// aren't weighed against each other. Between copies that can't be compared, standing and then
/// the UID decide.
fn readiest<Id: Copy + Ord>(copies: &[Ready<Id>]) -> Option<usize> {
    let undercuts = |a: &Ready<Id>, b: &Ready<Id>| a.0 != b.0
        && a.0.iter().zip(&b.0).all(|(x, y)| x == y || x.1 <= y.0);
    (0..copies.len()).filter(|&i| !copies.iter().any(|other| undercuts(other, &copies[i])))
        .min_by_key(|&i| (copies[i].1, copies[i].2))
}

/// Copies of a weapon in the same state are worth the same to the search. Use the readiest ones.
fn prefer_ready(build: &mut Build, assets: &Assets, request: &Request) {
    let mut groups: BTreeMap<(&str, u32, u32), Vec<Ready<u32>>> = BTreeMap::new();
    let mut group_of = BTreeMap::new();
    for a in &assets.assets {
        let (State::Resolved { uid, .. }, c) = (&a.state, &a.candidate) else { continue };
        if c.kind != Kind::Weapon || request.required_weapons.contains(uid) || request.weapon_skills.contains_key(uid) || assets.assumed.contains_key(uid) { continue; }
        let Some((p, standing)) = usable(&a.state, request.progression) else { continue };
        let Some(skill) = p.skill_level else { continue };
        let key = (c.item_id.as_str(), p.uncap.value, skill.value);
        groups.entry(key).or_default().push((needs(c.kind, p), standing, *uid));
        group_of.insert(*uid, key);
    }
    for (pick, label) in build.selections.weapons.iter_mut().zip(&mut build.weapons) {
        // A required copy and one with stated skills are in no group, so it stays where it is.
        let Some(group) = pick.copy_uid.and_then(|uid| group_of.get(&uid)).and_then(|key| groups.get_mut(key)) else { continue };
        let Some(best) = readiest(group) else { continue };
        let uid = group.remove(best).2;
        pick.copy_uid = Some(uid);
        *label = format!("{} [{} #{uid}]", pick.name, pick.id);
    }
}

/// Judges the finished team again without each piece, with other owned copies, and with upgraded
/// ones in their other state.
#[allow(clippy::too_many_arguments)]
fn worth(rules: &Rules, catalog: &Catalog, inv: &Inventory, assets: &Assets, pool: &Pool, request: &Request, build: &Build, weapons: Vec<u32>)
    -> TeamWorth
{
    let copy = |kind: Kind, of: &dyn Fn(&Candidate) -> bool| assets.assets.iter().zip(&pool.outcomes)
        .find(|(a, o)| a.candidate.kind == kind && **o != Outcome::SpareSummon && of(&a.candidate)).map(|(a, _)| a);
    let weapon = |uid: u32| copy(Kind::Weapon, &|c| c.uid == i64::from(uid));
    let summon = |id: &str| copy(Kind::Summon, &|c| c.item_id == id);
    let counted = request.progression == Progression::Obtainable;
    // The state that the team doesn't count, if an upgrade lies between the two.
    type Other = (std::result::Result<Profile, Vec<Gap>>, [Stage; 2]);
    let other = |state: &State| -> Option<Other> {
        let State::Resolved { current, potential: Some(p), .. } = state else { return None };
        let raised = [Some(p.uncap), p.level, p.skill_level].into_iter().flatten().any(|s| matches!(s.basis, Basis::Upgrade { .. }));
        let stage = |of: fn(Setting<u32>) -> u32| Stage { uncap: of(p.uncap), level: p.level.map(of), skill_level: p.skill_level.map(of) };
        let stages = [stage(|s| match s.basis { Basis::Upgrade { from } => from, _ => s.value }), stage(|s| s.value)];
        raised.then(|| (if counted { current.clone().map(|p| *p) } else { Ok((**p).clone()) }, stages))
    };
    let (mut weapon_states, mut summon_states, mut upgrades) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for (n, used) in weapons.iter().enumerate() {
        let uid = catalog.real(*used);
        let Some(a) = weapon(uid) else { continue };
        let skills = pool.skills.get(used);
        let state = match skills { Some(s) if assets.assumed.contains_key(&uid) => rules.assumed_state(&a.candidate, s), _ => a.state.clone() };
        match other(&state) {
            Some((Ok(Profile { mechanics: Mechanics::Weapon(w), .. }), stages)) => {
                let configured = skills.and_then(|s| rules.configured(&w.id, s, w.skill_level));
                weapon_states.insert(n, (w, configured));
                upgrades.insert((true, n), (vec![], stages));
            }
            Some((Err(gaps), stages)) => { upgrades.insert((true, n), (gaps, stages)); }
            _ => {}
        }
    }
    for (n, pick) in build.selections.summons.iter().enumerate().filter(|(n, _)| *n != 1) {
        match summon(&pick.id).and_then(|a| other(&a.state)) {
            Some((Ok(Profile { uncap, mechanics: Mechanics::Summon { atk, main, sub }, .. }), stages)) => {
                summon_states.insert(n, Summon { name: pick.name.clone(), stage: uncap.value, atk, main: main.effects, sub: sub.effects });
                upgrades.insert((false, n), (vec![], stages));
            }
            Some((Err(gaps), stages)) => { upgrades.insert((false, n), (gaps, stages)); }
            _ => {}
        }
    }
    let known: Vec<(bool, Vec<Drawback>)> = weapons.iter().map(|used| (request.required_weapons.contains(&catalog.real(*used)),
        catalog.resolved.get(used).map(drawbacks).unwrap_or_default())).collect();
    let job = Job { id: build.class_id.clone(), skills: build.skills.clone() };
    let team = Finished { raid: &request.raid, job, ca: request.plan != Plan::Normal, plan: request.plan, build, weapons, weapon_states, summon_states };
    let found = catalog.worth(inv, &team);
    debug_assert!(found.is_some(), "the finished team can't be ranked again");
    let Some(super::worth::TeamWorth { weapons, summons, front }) = found else { return TeamWorth::default() };
    let mut upgrade = |at: (bool, usize), judged: Option<Judged>| upgrades.remove(&at).map(|(gaps, [from, to])| {
        let (result, strategy, change) = judged.map_or((None, None, None), |j| (Some(j.result), j.strategy, j.change));
        UpgradeWorth { counted, from, to, result, strategy, change, gaps }
    });
    let alternative = |a: &Asset, name: &str, weapon_skills, judged| {
        let (p, standing) = usable(&a.state, request.progression)?;
        Some(Alternative { uid: a.candidate.uid.to_string(), item_id: a.candidate.item_id.clone(), name: name.into(), standing,
            uncap: p.uncap, level: p.level, skill_level: p.skill_level, limits: p.limits.clone(), weapon_skills, tools: None, drawbacks: vec![], judged })
    };
    let mut all = TeamWorth::default();
    for (n, others) in front.into_iter().enumerate() {
        let alternatives = others.best.into_iter().filter_map(|m| {
            let found = alternative(copy(Kind::Character, &|c| c.item_id == m.id)?, &catalog.facts.actors.get(&m.id)?.name, vec![], m.judged)?;
            Some(Alternative { tools: Some(m.tools), ..found })
        }).collect();
        all.characters.insert(n, CharacterWorth { alternatives, compared: others.compared, kept_out: others.kept_out });
    }
    for (n, w) in weapons.into_iter().enumerate() {
        let alternatives = w.alternatives.into_iter().filter_map(|(used, judged)| {
            let uid = catalog.real(used);
            let a = weapon(uid)?;
            let id = &a.candidate.item_id;
            let stars = inv.weapons.iter().find(|c| c.uid == uid).map_or(0, |c| c.uncap);
            let none = Skills::new();
            let weapon_skills = rules.skills_used(id, stars, pool.skills.get(&used).unwrap_or(&none), request.weapon_skills.get(&uid));
            let w = catalog.resolved.get(&used)?;
            Some(Alternative { drawbacks: drawbacks(w), ..alternative(a, &w.name, weapon_skills, judged)? })
        }).collect();
        let (required, drawbacks) = known[n].clone();
        let (alternatives, if_not_required) = if required { (vec![], alternatives) } else { (alternatives, vec![]) };
        all.weapons.insert(n, PieceWorth { without: w.without, required, alternatives, if_not_required, drawbacks, compared: w.compared, kept_out: w.kept_out.0,
            equip_limit: w.kept_out.1.into_iter().map(|(rule, uid)| Taken { rule, uid }).collect(), upgrade: upgrade((true, n), w.other_state) });
    }
    for (n, w) in summons {
        let alternatives = w.alternatives.into_iter().filter_map(|(id, judged)| {
            alternative(summon(&id)?, &catalog.summons.get(&id)?.name, vec![], judged)
        }).collect();
        all.summons.insert(n, PieceWorth { without: w.without, required: false, alternatives, if_not_required: vec![], drawbacks: vec![], compared: w.compared, kept_out: 0, equip_limit: vec![], upgrade: upgrade((false, n), w.other_state) });
    }
    all
}

/// `Err` outside is a pack mismatch. A refusal is a normal answer.
pub fn recommend(rules: &Rules, snapshot: &Snapshot, request: &Request)
    -> Result<std::result::Result<Box<Recommendation>, Box<Refusal>>>
{
    let assets = rules.resolve_open(rules.catalog.resolve(snapshot), &request.weapon_skills)?;
    let identity = identify(&assets, request);
    let reviewed = |assets: Assets, outcomes: Vec<Outcome>| -> Vec<Reviewed> {
        assets.assets.into_iter().zip(outcomes).map(|(asset, outcome)| Reviewed { asset, outcome }).collect()
    };
    let Some(element) = rules.encounter(&request.raid) else {
        // Without an encounter there is no element to sort by.
        return Ok(Err(Box::new(Refusal { identity, reason: Reason::UnsupportedEncounter, assets: vec![] })));
    };
    let stated = |uid: &u32| assets.assets.iter().any(|a| a.candidate.kind == Kind::Weapon
        && a.candidate.uid == i64::from(*uid) && rules.selectable(&a.candidate.item_id));
    if let Some(uid) = request.weapon_skills.keys().find(|uid| !stated(uid)) {
        let outcomes = collect(rules, &assets, element, request).outcomes;
        return Ok(Err(Box::new(Refusal { identity, reason: Reason::WeaponSkills(*uid), assets: reviewed(assets, outcomes) })));
    }
    let mut pool = collect(rules, &assets, element, request);
    let Prepared { catalog, inventory, support, jobs, refused, reserves_pruned } = match packages(rules, request).and_then(|jobs| prepare(rules, &mut pool, element, request, jobs)) {
        Ok(p) => p,
        Err(reason) => return Ok(Err(Box::new(Refusal { identity, reason, assets: reviewed(assets, pool.outcomes) }))),
    };
    // One search per package keeps each within its own budget. Priorities are comparable.
    let (mut chosen, mut failed, mut open): (Option<(Build, Pruned)>, _, _) = (None, Vec::new(), false);
    let found = spread(&jobs, |job| {
        let inventory = Inventory { jobs: vec![job.clone()], ..inventory.clone() };
        catalog.build_or_recover(&inventory, &request.raid, request.plan != Plan::Normal, request.plan)
    });
    for (job, found) in jobs.into_iter().zip(found) {
        let id = job.id;
        match found {
            Ok(b) if chosen.as_ref().is_none_or(|old| b.0.priority > old.0.priority) => chosen = Some(b),
            Ok(_) => {}
            Err(miss) => {
                open |= miss.open;
                failed.push(Attempt { class: id, why: miss.why, text: miss.reason });
            }
        }
    }
    if let Some((build, _)) = &mut chosen {
        let ca = request.plan != Plan::Normal;
        catalog.polish(&inventory, &request.raid, ca, request.plan, build);
        build.evaluation = catalog.explain_build(&inventory, &request.raid, ca, request.plan, build).map(Box::new);
    }
    let picked = chosen.iter().flat_map(|(b, _)| &b.selections.summons).map(|s| &s.id);
    let listed: BTreeSet<&String> = picked.chain(catalog.subs.keys()).chain(catalog.subs.values().chain(catalog.weaker_subs.values().flatten()).flatten().flatten()).collect();
    for (a, outcome) in assets.assets.iter().zip(&mut pool.outcomes) {
        if a.candidate.kind == Kind::Summon && *outcome == Outcome::NotChosen && !listed.contains(&a.candidate.item_id) {
            *outcome = Outcome::NotShortlisted;
        }
    }
    let Some((mut build, pruned)) = chosen else {
        let reason = if open { Reason::SearchLimited(failed) } else { Reason::NoTeam(failed) };
        return Ok(Err(Box::new(Refusal { identity, reason, assets: reviewed(assets, pool.outcomes) })));
    };

    let pruned = Pruned { reserves: reserves_pruned, ..pruned };
    let mut weapon_skills = BTreeMap::new();
    let mut ranked_with: Vec<u32> = build.selections.weapons.iter().filter_map(|w| w.copy_uid).collect();
    for (pick, label) in build.selections.weapons.iter_mut().zip(&mut build.weapons) {
        let Some(used) = pick.copy_uid else { continue };
        let uid = catalog.real(used);
        if uid != used {
            pick.copy_uid = Some(uid);
            *label = format!("{} [{} #{uid}]", pick.name, pick.id);
        }
        let stars = inventory.weapons.iter().find(|c| c.uid == uid).map_or(0, |c| c.uncap);
        let none = Skills::new();
        let list = rules.skills_used(&pick.id, stars, pool.skills.get(&used).unwrap_or(&none), request.weapon_skills.get(&uid));
        if !list.is_empty() { weapon_skills.insert(uid, list); }
    }
    prefer_ready(&mut build, &assets, request);
    // Copies in the same state are worth the same, but the team names the ready one.
    for (used, pick) in ranked_with.iter_mut().zip(&build.selections.weapons) {
        if let (false, Some(uid)) = (catalog.variant_of.contains_key(used), pick.copy_uid) { *used = uid; }
    }
    let worth = worth(rules, &catalog, &inventory, &assets, &pool, request, &build, ranked_with);
    let picks = &build.selections;
    let (mut unclear, mut doubts): (_, [Vec<(&str, SourceKind, usize)>; 2]) = (BTreeSet::new(), Default::default());
    let mut hp = Vec::new();
    let mut evaluation = build.evaluation.take();
    let mut withheld: BTreeMap<String, Vec<(String, AbilityGap)>> = BTreeMap::new();
    let mut lower = BTreeMap::new();
    let mut front = Vec::new();
    if let Some(e) = &mut evaluation { e.add_aura(1, &support.aura, element, Some(request.plan)); }
    if !support.aura.withheld.is_empty() { unclear.insert((support.name.as_str(), 1)); }
    for (a, outcome) in assets.assets.iter().zip(&mut pool.outcomes) {
        if *outcome != Outcome::NotChosen { continue; }
        let c = &a.candidate;
        let position = match c.kind {
            Kind::Character => picks.characters.iter().position(|s| s.id == c.item_id),
            Kind::Weapon => picks.weapons.iter().position(|s| s.copy_uid.map(i64::from) == Some(c.uid)),
            // The second slot is the borrowed one, also when the player owns the same summon.
            Kind::Summon => picks.summons.iter().enumerate().position(|(n, s)| n != 1 && s.id == c.item_id),
        };
        if let (Some(position), Some((profile, standing))) = (position, usable(&a.state, request.progression)) {
            *outcome = Outcome::Selected { position, standing };
            // The pieces of "Equipment ATK". Summons in aura slots add neither.
            if c.kind == Kind::Weapon || (c.kind == Kind::Summon && position <= 5) { hp.push(rules.hp(c.kind, &c.item_id, profile)); }
            let doubt = [Limit::TranscendenceUnknown, Limit::TranscendenceLeftOut].iter().position(|l| profile.limits.contains(l));
            if let Some(doubt) = doubt {
                doubts[doubt].push(match c.kind {
                    Kind::Character => (picks.characters[position].name.as_str(), if position < 3 { SourceKind::Character } else { SourceKind::Reserve }, position),
                    Kind::Weapon => (picks.weapons[position].name.as_str(), SourceKind::Weapon, position),
                    Kind::Summon => (picks.summons[position].name.as_str(), SourceKind::summon(position), position),
                });
            }
            if let Some(e) = &mut evaluation {
                e.add_limits(match c.kind {
                    Kind::Character => &[SourceKind::Character, SourceKind::Reserve],
                    Kind::Weapon => &[SourceKind::Weapon],
                    Kind::Summon => &[SourceKind::MainSummon, SourceKind::SubSummon],
                }, position, c.uid, standing, &profile.limits);
            }
            match &profile.mechanics {
                Mechanics::Summon { main, sub, .. } => {
                    let aura = if position == 0 { main } else { sub };
                    if !aura.withheld.is_empty() { unclear.insert((picks.summons[position].name.as_str(), position)); }
                    if let Some(e) = &mut evaluation { e.add_aura(position, aura, element, Some(request.plan)); }
                    if let Some(trance) = aura.trance {
                        build.evidence.push(Evidence::Summon { id: c.item_id.clone(), slot: position, message: trance.reasoning(request.plan) });
                    }
                    if let Some(wings) = aura.wings {
                        build.evidence.push(Evidence::Summon {
                            id: c.item_id.clone(), slot: position,
                            message: format!("{} {} amplifies all allies' damage by 10% at 12 Wings. Wings are lost if MC is knocked out. SIERO leaves this bonus out of the ranking.", wings.trigger(), picks.summons[position].name),
                        });
                    }
                }
                Mechanics::Character { withheld: gaps, .. } => {
                    withheld.insert(c.item_id.clone(), gaps.clone());
                    if position < 3 { front.push((position, c.item_id.clone(), picks.characters[position].name.clone(), profile.level)); }
                }
                Mechanics::Weapon(_) if rules.below_top(c.kind, &c.item_id, profile.uncap.value) => { lower.insert(position, profile.uncap.value); }
                Mechanics::Weapon(w) => if let (Some(e), Some(skills)) = (&mut evaluation, rules.grand_skills(&w.id, w.skill_level)) {
                    e.name_skills(position, &skills);
                },
            }
        }
    }
    let left_over = |a: &Asset, o: &Outcome, kind| a.candidate.kind == kind && matches!(o, Outcome::NotChosen | Outcome::NotShortlisted);
    let equip_limits: BTreeMap<u32, Vec<Taken>> = assets.assets.iter().zip(&pool.outcomes).filter(|(a, o)| left_over(a, o, Kind::Weapon)).filter_map(|(a, _)| {
        let uid = u32::try_from(a.candidate.uid).ok()?;
        let out = catalog.resolved.get(&uid)?;
        let taken: Vec<_> = picks.weapons.iter().filter_map(|s| {
            let uid = s.copy_uid?;
            Some(Taken { rule: exclusion(out, catalog.resolved.get(&uid)?)?, uid })
        }).collect();
        (!taken.is_empty()).then_some((uid, taken))
    }).collect();
    let sub_auras_empty = 8 - picks.summons.len().max(6);
    let open_places = [(Place::Character, 5usize.saturating_sub(picks.characters.len())), (Place::Weapon, 10usize.saturating_sub(picks.weapons.len())),
            (Place::Summon, 6usize.saturating_sub(picks.summons.len())), (Place::SubAura, if request.sub_aura_slots { sub_auras_empty } else { 0 })]
        .into_iter().filter(|(_, count)| *count > 0).map(|(place, count)| {
            let kind = place.takes();
            let left = kind != Kind::Character && assets.assets.iter().zip(&pool.outcomes)
                .any(|(a, o)| left_over(a, o, kind) && !(kind == Kind::Weapon && u32::try_from(a.candidate.uid).is_ok_and(|uid| equip_limits.contains_key(&uid))));
            OpenPlaces { kind: place, count, why: if left { Open::NoneHelps } else { Open::NothingLeft } }
        }).collect();
    let mut limits = Caveats::default();
    limits.about(N::FriendSummonNeeded, &[(SourceKind::SupportSummon, 1)], Some(support.support.uncap.into()),
        format!("Needs a friend with {} at {} stars.", support.name, support.support.uncap));
    limits.push(N::BaseAbilitiesOnly, "Characters count with their base abilities. Later enhancements are left out.");
    limits.push(N::SubSummonsShortlisted, "Sub summons are shortlisted, with one copy of each. Other choices may work.");
    for (n, s) in picks.characters[..3].iter().enumerate() {
        if !build.evidence.iter().any(|e| matches!(e, Evidence::Skill { actor_id, .. } if *actor_id == s.id)) {
            limits.about(N::NoReadableSkill, &[(SourceKind::Character, n)], None,
                format!("{} has no skill that this evaluation reads. Anyone could take that place.", s.name));
        }
    }
    if pruned.reserves { limits.push(N::ReservesShortlisted, "Only the three strongest reserve passives were compared."); }
    for ((code, text), copies) in [
        (N::TranscendenceNotRecorded, "Counted at 5 stars, because it isn't recorded whether they are transcended"),
        (N::TranscendenceLeftOut, "Counted at 5 stars, without what their transcendence adds"),
    ].into_iter().zip(&doubts) {
        if copies.is_empty() { continue; }
        let subjects: Vec<_> = copies.iter().map(|(_, kind, n)| (*kind, *n)).collect();
        let names: Vec<_> = copies.iter().map(|(name, ..)| *name).collect();
        limits.about(code, &subjects, None, format!("{text}: {}.", names.join(", ")));
    }
    if !unclear.is_empty() {
        let subjects: Vec<_> = unclear.iter().map(|(_, n)| (SourceKind::summon(*n), *n)).collect();
        let names: BTreeSet<_> = unclear.iter().map(|(name, _)| *name).collect();
        limits.about(N::AuraTextUnclear, &subjects, None,
            format!("Some aura effects are left out because their conditions are unclear: {}.", names.into_iter().collect::<Vec<_>>().join(", ")));
    }
    let empty = sub_auras_empty;
    if empty > 0 {
        limits.about(N::SubAuraSlotsEmpty, &[], Some(empty as f64),
            format!("{empty} sub aura {} empty.", if empty == 1 { "slot is" } else { "slots are" }));
    }
    if let Some(e) = &mut evaluation {
        e.complete(&rules.index, element, &withheld, &lower);
        let team = rules.abilities(&build.class_id, &build.skills, &front);
        (e.needs_coverage, e.needs) = needs::explain(rules.timing.as_ref(), &request.raid, &team, &e.checks);
    }
    build.evaluation = evaluation;
    build.match_details();
    report::derived(&mut build.details, hp.into_iter().sum());
    build.add_limits(limits);
    Ok(Ok(Box::new(Recommendation { identity, element, build, support, open_places, equip_limits, weapon_skills, worth, pruned, assets: reviewed(assets, pool.outcomes), refused_jobs: refused })))
}
