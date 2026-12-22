//! Recommendations from what a player owns, without an interface.
//!
//! Inventory snapshot -> neutral resolution -> progression policy -> the shared search. Only
//! resolved copies reach the search: there is no sample collection and no catalog maximum to
//! fall back on. What the Inventory doesn't record comes with the request. See docs/p5-contract.md.

use super::assumptions::{Asset, Assets, Basis, JobGap, Mechanics, Profile, Rules, State, Unsupported};
use super::aura::Aura;
use super::*;
use crate::inventory::{Kind, Snapshot};
use std::cmp::Reverse;

#[cfg(test)]
mod tests;

/// Which state of a copy may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Progression {
    /// Only what the player has, as far as SIERO knows.
    Current,
    /// The highest supported state of each owned copy. What that takes is marked per copy.
    Obtainable,
}

/// The summon a friend lends. Being able to borrow it is the player's statement.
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
    /// The player's state as assumed. At least one value isn't confirmed.
    Assumed,
    /// The current state couldn't be established. This is no evidence that an upgrade is needed.
    Unresolved,
    /// Above a value the player confirmed. Whether the team needs it is not evaluated.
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
    pub aura: Aura,
}

#[derive(Debug, Serialize)]
pub struct Recommendation {
    pub identity: Identity,
    pub element: Element,
    pub build: Build,
    pub support: Borrowed,
    /// Every registered copy, in kind and UID order.
    pub assets: Vec<Reviewed>,
    /// Packages that weren't compared, and why.
    pub refused_jobs: Vec<(String, Vec<JobGap>)>,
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
    /// Reviewed values exist for this uncap only.
    SupportUncap(u32),
    SupportElement,
    /// No main aura effect is verified for this summon.
    SupportAura,
    /// This copy isn't usable, isn't owned or is listed twice.
    RequiredWeapon(u32),
    TooFew { kind: Kind, usable: usize, needed: usize },
    NoMainSummon,
    /// The search ran and explains itself, per class package.
    NoTeam(Vec<(String, String)>),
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
    Ok(identify(&rules.resolve(rules.catalog.resolve(snapshot))?, request))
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
        return Some((p, if raised { Standing::Upgrade } else { Standing::Unresolved }));
    }
    let p = current.as_ref().ok()?;
    let confirmed = [Some(p.uncap), p.level, p.skill_level].into_iter().flatten()
        .all(|s| s.basis == Basis::Confirmed);
    Some((p, if confirmed { Standing::Confirmed } else { Standing::Assumed }))
}

/// Usable copies of the element, and what became of every asset.
#[derive(Default)]
struct Pool {
    /// Uncap and granted abilities.
    actors: BTreeMap<String, (u32, BTreeSet<String>)>,
    weapons: BTreeMap<u32, (CopyState, GridWeapon)>,
    summons: BTreeMap<String, Summon>,
    outcomes: Vec<Outcome>,
}

fn collect(rules: &Rules, assets: &Assets, element: Element, progression: Progression) -> Pool {
    let mut pool = Pool::default();
    // All supported copies of a summon have the same values, so take the one that is most ready.
    let mut ready: BTreeMap<&str, (Standing, i64)> = BTreeMap::new();
    for c in assets.assets.iter().filter(|a| a.candidate.kind == Kind::Summon) {
        if let Some((_, standing)) = usable(&c.state, progression) {
            let copy = (standing, c.candidate.uid);
            ready.entry(&c.candidate.item_id).and_modify(|old| *old = copy.min(*old)).or_insert(copy);
        }
    }
    for a in &assets.assets {
        let c = &a.candidate;
        let outcome = match (&a.state, usable(&a.state, progression)) {
            (State::Resolved { .. }, _) if rules.element(c.kind, &c.item_id) != Some(element) => Outcome::OtherElement,
            (State::Resolved { .. }, None) => Outcome::NoCurrentProfile,
            (State::Resolved { uid, .. }, Some((p, _))) => match &p.mechanics {
                Mechanics::Character { abilities, .. } => {
                    pool.actors.insert(c.item_id.clone(), (p.uncap.value, abilities.iter().cloned().collect()));
                    Outcome::NotChosen
                }
                Mechanics::Weapon(w) => {
                    let copy = CopyState { uid: *uid, id: c.item_id.clone(), uncap: p.uncap.value, skill_level: w.skill_level };
                    pool.weapons.insert(*uid, (copy, w.clone()));
                    Outcome::NotChosen
                }
                Mechanics::Summon { .. } if ready[c.item_id.as_str()].1 != c.uid => Outcome::SpareSummon,
                Mechanics::Summon { atk, main, sub } => {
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
    pool
}

fn best(list: &[Bonus], element: Element, stat: &str) -> i64 {
    list.iter().filter(|b| b.stat == stat && engine::applies_to_element(b, element))
        .map(|b| (b.value * 100.) as i64).max().unwrap_or(0)
}

/// Mains, stat subs and aura-only candidates. Bounded, so another choice could be better.
fn shortlist(pool: &Pool, element: Element, aura_slots: bool) -> std::result::Result<[Vec<String>; 3], Reason> {
    let summons = &pool.summons;
    if summons.len() < 5 {
        return Err(Reason::TooFew { kind: Kind::Summon, usable: summons.len(), needed: 5 });
    }
    let score = |id: &String, stat: &str| best(&summons[id].main, element, stat);
    let mut left: Vec<String> = summons.keys().cloned().collect();
    let mut mains = Vec::new();
    // The strongest of each kind, when enough others remain for the sub slots.
    let spare = summons.len().saturating_sub(if aura_slots { 6 } else { 4 });
    for stat in ["atk", "aura_boost"] {
        let top = left.iter().filter(|id| score(id, stat) > 0).min_by_key(|id| (Reverse(score(id, stat)), id.as_str())).cloned();
        if let Some(id) = top.filter(|_| mains.is_empty() || spare > mains.len()) {
            left.retain(|x| *x != id);
            mains.push(id);
        }
    }
    if mains.is_empty() { return Err(Reason::NoMainSummon); }
    left.sort_by_key(|id| (Reverse(summons[id].atk as i64), id.clone()));
    let stat_subs: Vec<_> = left.drain(..4).collect();
    let mut auras = Vec::new();
    if aura_slots {
        // One more HP aura than caps, because the strongest of a kind may already sit in a stat slot.
        for stat in ["hp", "damage_cap", "hp"] {
            let id = left.iter().min_by_key(|id| (Reverse(best(&summons[*id].sub, element, stat)), Reverse(summons[*id].atk as i64), id.as_str())).cloned();
            if let Some(id) = id {
                left.retain(|x| *x != id);
                auras.push(id);
            }
        }
    }
    Ok([mains, stat_subs, auras])
}

/// Two reserves by their passives and two that the front line needs least.
fn bench(actors: &BTreeMap<String, Actor>, element: Element) -> BTreeMap<String, u32> {
    let passive = |a: &Actor| a.skills.iter().map(|s| {
        s.starting_bar + if Some(s.family.as_str()) == engine::omega_family(element) { s.family_passive } else { 0 }
    }).max().unwrap_or(0);
    let (mut picked, mut names) = (BTreeMap::new(), BTreeSet::new());
    let mut order: Vec<_> = actors.iter().filter(|(_, a)| passive(a) > 0).collect();
    order.sort_by_key(|(id, a)| (Reverse(passive(a)), a.skills.len(), id.as_str()));
    order.truncate(2);
    let mut spare: Vec<_> = actors.iter().collect();
    spare.sort_by_key(|(id, a)| (a.skills.len(), id.as_str()));
    for (id, a) in order.into_iter().chain(spare) {
        if picked.len() < 4 && !picked.contains_key(id) && names.insert(a.name.as_str()) { picked.insert(id.clone(), a.uncap); }
    }
    picked
}

fn borrow(rules: &Rules, wanted: Option<&Support>, element: Element) -> std::result::Result<(Borrowed, Summon), Reason> {
    let wanted = wanted.ok_or(Reason::NoSupportGiven)?;
    let (name, own, top, state) = rules.support(&wanted.id).ok_or(Reason::UnknownSupport)?;
    let (atk, main) = state.map_err(|why| Reason::SupportUnsupported(why.to_vec()))?;
    if own != element { return Err(Reason::SupportElement); }
    if wanted.uncap != top { return Err(Reason::SupportUncap(top)); }
    if best(&main.effects, element, "atk") + best(&main.effects, element, "aura_boost") == 0 { return Err(Reason::SupportAura); }
    Ok((
        Borrowed { support: wanted.clone(), name: name.into(), aura: main.clone() },
        Summon { name: name.into(), stage: top, atk, main: main.effects.clone(), sub: vec![] },
    ))
}

/// Everything the search is given, except the class.
struct Prepared {
    catalog: Catalog,
    inventory: Inventory,
    support: Borrowed,
    jobs: Vec<Job>,
    refused: Vec<(String, Vec<JobGap>)>,
}

fn prepare(rules: &Rules, pool: &mut Pool, element: Element, request: &Request) -> std::result::Result<Prepared, Reason> {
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
    let (support, borrowed) = borrow(rules, request.support.as_ref(), element)?;
    for (n, uid) in request.required_weapons.iter().enumerate() {
        if !pool.weapons.contains_key(uid) || request.required_weapons[..n].contains(uid) || n == 9 {
            return Err(Reason::RequiredWeapon(*uid));
        }
    }
    for (kind, usable, needed) in [(Kind::Character, pool.actors.len(), 5), (Kind::Weapon, pool.weapons.len(), 10)] {
        if usable < needed { return Err(Reason::TooFew { kind, usable, needed }); }
    }
    let [mains, fixed_subs, sub_options] = shortlist(pool, element, request.sub_aura_slots)?;

    // Scope the facts to what the profiles grant. The stage check then compares the player's
    // stage with itself, and no ability beyond the profile is left to find.
    let facts = rules.scoped_facts(&request.raid, jobs.iter().map(|j| j.id.as_str()), &pool.actors);
    let inventory = Inventory {
        front: facts.actors.iter().map(|(id, a)| (id.clone(), a.uncap)).collect(),
        reserves: bench(&facts.actors, element),
        jobs: vec![],
        weapons: pool.weapons.values().map(|(copy, _)| copy.clone()).collect(),
        locked_subs: request.required_weapons.clone(),
        summons: pool.summons.iter().map(|(id, s)| (id.clone(), s.stage)).collect(),
        mains, fixed_subs, sub_options,
        support: support.support.id.clone(),
        support_stage: support.support.uncap,
    };
    let catalog = Catalog {
        element, facts,
        // Both stay empty of anything the player doesn't own.
        weapons: BTreeMap::new(),
        summons: std::mem::take(&mut pool.summons),
        resolved: std::mem::take(&mut pool.weapons).into_iter().map(|(uid, (_, w))| (uid, w)).collect(),
        borrowed: Some(borrowed),
        configured: BTreeMap::new(),
        sabre: BTreeSet::new(),
        personal: true,
    };
    Ok(Prepared { catalog, inventory, support, jobs, refused })
}

/// Copies of a weapon in the same state are worth the same to the search. Use the ready ones.
fn prefer_ready(build: &mut Build, assets: &Assets, element: Element, rules: &Rules, request: &Request) {
    let copies: BTreeMap<u32, (&str, u32, u32, Standing)> = assets.assets.iter().filter_map(|a| {
        let State::Resolved { uid, .. } = a.state else { return None };
        let (p, standing) = usable(&a.state, request.progression)?;
        let c = &a.candidate;
        (c.kind == Kind::Weapon && rules.element(c.kind, &c.item_id) == Some(element))
            .then_some((uid, (c.item_id.as_str(), p.uncap.value, p.skill_level?.value, standing)))
    }).collect();
    let mut used: BTreeSet<u32> = build.selections.weapons.iter().filter_map(|w| w.copy_uid).collect();
    for (pick, label) in build.selections.weapons.iter_mut().zip(&mut build.weapons) {
        let Some(uid) = pick.copy_uid.filter(|uid| !request.required_weapons.contains(uid)) else { continue };
        let Some(&(id, uncap, skill, standing)) = copies.get(&uid) else { continue };
        let better = copies.iter().filter(|(other, c)| (c.0, c.1, c.2) == (id, uncap, skill) && c.3 < standing && !used.contains(other))
            .min_by_key(|(other, c)| (c.3, **other)).map(|(other, _)| *other);
        if let Some(better) = better {
            used.remove(&uid);
            used.insert(better);
            pick.copy_uid = Some(better);
            *label = format!("{} [{id} #{better}]", pick.name);
        }
    }
}

/// `Err` outside is a pack mismatch. A refusal is a normal answer.
pub fn recommend(rules: &Rules, snapshot: &Snapshot, request: &Request)
    -> Result<std::result::Result<Box<Recommendation>, Box<Refusal>>>
{
    let assets = rules.resolve(rules.catalog.resolve(snapshot))?;
    let identity = identify(&assets, request);
    let reviewed = |assets: Assets, outcomes: Vec<Outcome>| -> Vec<Reviewed> {
        assets.assets.into_iter().zip(outcomes).map(|(asset, outcome)| Reviewed { asset, outcome }).collect()
    };
    let Some(element) = rules.encounter(&request.raid) else {
        // Without an encounter there is no element to sort by.
        return Ok(Err(Box::new(Refusal { identity, reason: Reason::UnsupportedEncounter, assets: vec![] })));
    };
    let mut pool = collect(rules, &assets, element, request.progression);
    let Prepared { catalog, mut inventory, support, jobs, refused } = match prepare(rules, &mut pool, element, request) {
        Ok(p) => p,
        Err(reason) => return Ok(Err(Box::new(Refusal { identity, reason, assets: reviewed(assets, pool.outcomes) }))),
    };
    // One search per package keeps each within its own budget. Priorities are comparable.
    let (mut chosen, mut failed): (Option<Build>, _) = (None, Vec::new());
    for job in jobs {
        let id = job.id.clone();
        inventory.jobs = vec![job];
        match catalog.build_for(&inventory, &request.raid, request.plan != Plan::Normal, Search::Bounded, request.plan) {
            Ok(b) if chosen.as_ref().is_none_or(|old| b.priority > old.priority) => chosen = Some(b),
            Ok(_) => {}
            Err(why) => failed.push((id, why)),
        }
    }
    let listed: BTreeSet<&String> = inventory.mains.iter().chain(&inventory.fixed_subs).chain(&inventory.sub_options).collect();
    for (a, outcome) in assets.assets.iter().zip(&mut pool.outcomes) {
        if a.candidate.kind == Kind::Summon && *outcome == Outcome::NotChosen && !listed.contains(&a.candidate.item_id) {
            *outcome = Outcome::NotShortlisted;
        }
    }
    let Some(mut build) = chosen else {
        return Ok(Err(Box::new(Refusal { identity, reason: Reason::NoTeam(failed), assets: reviewed(assets, pool.outcomes) })));
    };

    prefer_ready(&mut build, &assets, element, rules, request);
    let picks = &build.selections;
    let mut unclear = BTreeSet::new();
    if !support.aura.withheld.is_empty() { unclear.insert(support.name.as_str()); }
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
            if let Mechanics::Summon { main, sub, .. } = &profile.mechanics {
                let aura = if position == 0 { main } else { sub };
                if !aura.withheld.is_empty() { unclear.insert(picks.summons[position].name.as_str()); }
            }
        }
    }
    let mut limits = vec![
        format!("Needs a friend with {} at {} stars.", support.name, support.support.uncap),
        "Characters count with their base abilities. Later enhancements are left out.".to_string(),
        "Reserves and summons are shortlisted, with one copy of each summon. Other choices may work.".to_string(),
    ];
    if !unclear.is_empty() {
        limits.push(format!("Some aura effects are left out because their conditions are unclear: {}.", unclear.into_iter().collect::<Vec<_>>().join(", ")));
    }
    let empty = 8 - picks.summons.len();
    if empty > 0 {
        limits.push(format!("{empty} sub aura {} empty.", if empty == 1 { "slot is" } else { "slots are" }));
    }
    build.limits.extend(limits);
    Ok(Ok(Box::new(Recommendation { identity, element, build, support, assets: reviewed(assets, pool.outcomes), refused_jobs: refused })))
}
