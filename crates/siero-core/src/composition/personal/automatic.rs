//! Picks the class, its skills and the support summon from what the player said is available.
//!
//! It only decides what to ask. The answer always comes from `recommend` with one explicit
//! request, so every automatic team can be repeated as a chosen one, and ranking stays the same.

use super::super::lending::{lending, Lending};
use super::*;
use crate::class_equipment::{self, Candidate as EquipmentCandidate, Decision, Equipped, Known, OptionProfile, Ownership, Problem, Selection};
use crate::composition::assumptions::Choice;

/// Searches for class packages, and support summons compared. More would only take longer.
const MOST_SEARCHES: usize = 12;
const MOST_SUPPORTS: usize = 40;
/// Other support summons to name.
const MOST_OTHERS: usize = 5;

/// What the player said about classes or class skills. Whatever is in neither list is unknown: it is
/// considered, and the answer says that nobody confirmed it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stated {
    #[serde(default)]
    pub unlocked: BTreeSet<String>,
    #[serde(default)]
    pub locked: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Available {
    /// By class ID. A class brings its own skills.
    #[serde(default)]
    pub classes: Stated,
    /// By the engine's source key.
    #[serde(default)]
    pub skills: Stated,
    /// Only these support summons. Without a list, every one with values that friends are known to
    /// be able to lend.
    #[serde(default)]
    pub supports: Option<Vec<Support>>,
}

/// What may be used for one answer.
struct Considered {
    classes: BTreeSet<String>,
    supports: Vec<Support>,
    unlocked: BTreeSet<String>,
    confirmed: Confirmed,
}

/// What the player said is unlocked.
struct Confirmed {
    classes: BTreeSet<String>,
    skills: BTreeSet<String>,
}

impl Confirmed {
    fn class(&self, id: &str) -> Unlock { Unlock::of(self.classes.contains(id)) }
    fn skill(&self, source: &str) -> Unlock { Unlock::of(self.skills.contains(source)) }
}

impl Considered {
    fn new(rules: &Rules, wish: &Wish) -> Self {
        let Available { classes, skills, supports } = &wish.available;
        let all = &rules.facts.classes;
        let own = |ids: &BTreeSet<String>| ids.iter().filter_map(|id| all.get(id)).flat_map(|c| &c.own).map(|s| s.source.clone()).collect::<BTreeSet<_>>();
        let confirmed = Confirmed { classes: classes.unlocked.clone(), skills: own(&classes.unlocked).union(&skills.unlocked).cloned().collect() };
        let considered = all.iter().filter(|(id, c)| !c.own.is_empty() && !classes.locked.contains(*id)).map(|(id, _)| id.clone()).collect();
        let brought = own(&considered);
        // A skill that only locked classes bring can't be there either.
        let lost: BTreeSet<_> = own(&classes.locked).difference(&brought).cloned().collect();
        let mut unlocked: BTreeSet<_> = all.values().flat_map(|c| c.options.values()).map(|s| s.source.clone())
            .filter(|s| confirmed.skills.contains(s) || !(skills.locked.contains(s) || lost.contains(s))).collect();
        unlocked.extend(brought);
        // A friend's copy is taken at the highest uncap SIERO has values for.
        let mut supports = supports.clone().unwrap_or_else(|| rules.supports().filter(|s| lending(s.0) == Lending::Checked)
            .filter_map(|(id, _, _, uncaps)| Some(Support { id: id.into(), uncap: uncaps.into_iter().max()? })).collect());
        // A refusal can name one of them, and has to name the same one every time.
        supports.sort_by(|a, b| (&a.id, a.uncap).cmp(&(&b.id, b.uncap)));
        Self { classes: considered, supports, unlocked, confirmed }
    }

    /// How many unlocks of this package nobody confirmed.
    fn open(&self, rules: &Rules, job: &Job) -> usize {
        let options = &rules.facts.classes[&job.id].options;
        std::iter::once(self.confirmed.class(&job.id)).chain(job.skills.iter().map(|s| self.confirmed.skill(&options[s].source)))
            .filter(|u| *u == Unlock::NotConfirmed).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unlock {
    Confirmed,
    /// Nobody said that it is unlocked. That isn't "locked".
    NotConfirmed,
}

impl Unlock {
    fn of(confirmed: bool) -> Self { if confirmed { Unlock::Confirmed } else { Unlock::NotConfirmed } }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsedClass {
    pub id: String,
    pub unlock: Unlock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsedSkill {
    pub key: String,
    pub name: String,
    pub unlock: Unlock,
}

/// The class and the equipped skills of a team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Used {
    pub class: UsedClass,
    pub skills: Vec<UsedSkill>,
}

/// The selectable skills of one weapon, as slot and key.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatedSkills {
    /// The item they were stated for. A restored backup can give a UID to another one.
    pub item_id: String,
    pub skills: Skills,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wish {
    pub raid: String,
    pub plan: Plan,
    pub progression: Progression,
    pub available: Available,
    /// Without a statement they count as closed.
    #[serde(default)]
    pub sub_aura_slots: Option<bool>,
    /// Only this class.
    #[serde(default)]
    pub class: Option<String>,
    /// One optional class equipment selection. Legacy requests omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_equipment: Option<Selection>,
    /// Only these skills, by name. They need a class.
    #[serde(default)]
    pub skills: Option<Vec<String>>,
    /// Only this support summon.
    #[serde(default)]
    pub support: Option<Support>,
    #[serde(default)]
    pub required_weapons: Vec<u32>,
    /// By copy. One that no longer matches the registered item is left out and reported.
    #[serde(default)]
    pub weapon_skills: BTreeMap<u32, StatedSkills>,
}

/// What was compared to pick them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Compared {
    /// Packages that differ in something the evaluation reads, and how many had a full search.
    pub packages: usize,
    pub packages_searched: usize,
    pub supports: usize,
    pub supports_searched: usize,
    /// Something that could do as well or better had no full search.
    pub left_out: bool,
}

#[derive(Debug, Serialize)]
pub struct Answer {
    /// The request that was answered. Asking it again gives the same result.
    pub request: Request,
    pub compared: Compared,
    /// Other classes that the evaluation can't tell from the chosen one.
    pub same_classes: Vec<UsedClass>,
    /// Only with a team.
    pub package: Option<Used>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_equipment: Option<Decision>,
    pub sub_aura_slots_stated: bool,
    /// Other support summons that give a team with the same class package, the best one first.
    pub other_supports: Vec<Support>,
    /// Copies whose stated skills were left out, because the UID belongs to another item or to none.
    pub ignored_weapon_skills: Vec<u32>,
    pub result: std::result::Result<Box<Recommendation>, Box<Refusal>>,
}

/// Packages with the same main weapon types and tools.
struct Package {
    job: Job,
    /// Unlocks nobody confirmed.
    open: usize,
    weapons: BTreeSet<String>,
    tools: Tools,
    others: Vec<String>,
}

/// Later rows first. Class IDs start with the family and the row, two digits each.
fn row(id: &str) -> Reverse<u32> { Reverse(id.get(2..4).and_then(|n| n.parse().ok()).unwrap_or(0)) }

/// Every available package that no other one covers.
fn offers(rules: &Rules, wish: &Wish, raid: &Encounter, considered: &Considered, specific: Option<&OptionProfile>) -> Vec<Package> {
    let unlocked = &considered.unlocked;
    let mut ids: Vec<_> = considered.classes.iter().filter(|id| wish.class.as_ref().is_none_or(|c| c == *id)).collect();
    if let Some(profile) = specific {
        ids.retain(|id| profile.classes.contains(&id.as_str()));
    }
    ids.sort_by_key(|id| (considered.confirmed.class(id) == Unlock::NotConfirmed, row(id), *id));
    let mut found: BTreeMap<(BTreeSet<String>, Tools), Package> = BTreeMap::new();
    for id in ids {
        let Some(class) = rules.facts.classes.get(id).filter(|c| !c.own.is_empty()) else { continue };
        let lists: Vec<Vec<&String>> = match &wish.skills {
            Some(list) => match rules.job(id, list, unlocked) {
                Ok(_) => vec![list.iter().collect()],
                Err(_) => continue,
            },
            None => {
                let useful: Vec<_> = class.options.iter()
                    .filter(|(_, s)| unlocked.contains(&s.source) && raid.tools(std::iter::once(*s)) != Tools::default())
                    .map(|(name, _)| name).collect();
                let mut lists = vec![vec![]];
                let mut last = vec![(0, vec![])];
                for _ in 0..3 {
                    last = last.iter().flat_map(|(from, list)| (*from..useful.len()).map(|i| (i + 1, [&list[..], &[useful[i]]].concat()))).collect();
                    lists.extend(last.iter().map(|(_, list)| list.clone()));
                }
                // Confirmed skills come first, then smaller packages, so no skill is taken for nothing.
                lists.sort_by_key(|list: &Vec<&String>| (list.iter().filter(|s| considered.confirmed.skill(&class.options[**s].source) == Unlock::NotConfirmed).count(), list.len()));
                lists
            }
        };
        let mut kept: Vec<(Tools, Vec<&String>)> = Vec::new();
        for list in lists {
            let tools = raid.tools(class.own.iter().chain(list.iter().map(|s| &class.options[*s])));
            if kept.iter().any(|(t, _)| t.covers(&tools)) { continue; }
            kept.retain(|(t, _)| !tools.covers(t));
            kept.push((tools, list));
        }
        let weapons: BTreeSet<_> = class.weapons.iter().cloned().collect();
        for (tools, list) in kept {
            let job = Job { id: id.clone(), skills: list.into_iter().cloned().collect() };
            let open = considered.open(rules, &job);
            match found.entry((weapons.clone(), tools)) {
                std::collections::btree_map::Entry::Occupied(mut e) => {
                    let same = e.get_mut();
                    let other = if open < same.open { same.open = open; std::mem::replace(&mut same.job, job) } else { job };
                    same.others.push(other.id);
                }
                std::collections::btree_map::Entry::Vacant(e) => { e.insert(Package { job, open, weapons: weapons.clone(), tools, others: vec![] }); }
            }
        }
    }
    let all: Vec<_> = found.into_values().collect();
    let covered: Vec<bool> = all.iter().enumerate().map(|(n, b)| all.iter().enumerate()
        .any(|(m, a)| m != n && a.open <= b.open && a.tools.covers(&b.tools) && a.weapons.is_superset(&b.weapons))).collect();
    let mut list: Vec<_> = all.into_iter().zip(covered).filter(|(_, covered)| !covered).map(|(p, _)| p).collect();
    list.sort_by(|a, b| (a.open, row(&a.job.id), &a.job.id, &a.job.skills).cmp(&(b.open, row(&b.job.id), &b.job.id, &b.job.skills)));
    list
}

struct Scout {
    priority: Vec<i64>,
    front: Vec<String>,
}

fn scout(catalog: &Catalog, inventory: &Inventory, job: &Job, wish: &Wish) -> Option<Scout> {
    let inventory = Inventory { jobs: vec![job.clone()], ..inventory.clone() };
    let (mut build, _) = catalog.build_or_recover(&inventory, &wish.raid, wish.plan != Plan::Normal, wish.plan).ok()?;
    // The full search is judged by the finished team, like the final request.
    if !catalog.quick { catalog.polish(&inventory, &wish.raid, wish.plan != Plan::Normal, wish.plan, &mut build); }
    Some(Scout { priority: build.priority, front: build.selections.characters[..3].iter().map(|c| c.id.clone()).collect() })
}

/// The available support summons of this element with an aura that counts, the strongest first.
/// If there are none, the reason of the first one that isn't just of another element.
fn lenders(rules: &Rules, wish: &Wish, available: &[Support], element: Element) -> std::result::Result<Vec<(Borrowed, Summon)>, Support> {
    let mut wanted: Vec<_> = match &wish.support { Some(one) => vec![one], None => available.iter().collect() };
    let mut seen = BTreeSet::new();
    wanted.retain(|s| seen.insert((&s.id, s.uncap)));
    let mut found = Vec::new();
    let mut refused: Vec<(bool, &Support)> = Vec::new();
    for s in wanted {
        match borrow(rules, Some(s), element) {
            Ok(b) => found.push(b),
            Err(why) => refused.push((why == Reason::SupportElement, s)),
        }
    }
    if found.is_empty() {
        refused.sort_by_key(|r| r.0);
        if let Some((_, s)) = refused.first() { return Err((*s).clone()); }
    }
    let worth = |s: &Summon| best(&s.main, element, "atk") + best(&s.main, element, "aura_boost");
    found.sort_by(|a, b| (Reverse(worth(&a.1)), &a.0.support.id, Reverse(a.0.support.uncap)).cmp(&(Reverse(worth(&b.1)), &b.0.support.id, Reverse(b.0.support.uncap))));
    Ok(found)
}

/// What a summon's main aura raises, as (stat, group).
fn aura_kinds(s: &Summon) -> BTreeSet<(&str, &str)> {
    s.main.iter().map(|b| (b.stat.as_str(), b.group.as_str())).collect()
}

/// Validates a specific equipment request before class package equivalence and pruning.
fn specific(wish: &Wish, considered: &Considered, ownership: &Ownership) -> std::result::Result<Option<&'static OptionProfile>, Problem> {
    let Some(Selection::Specific { id, .. }) = &wish.class_equipment else { return Ok(None) };
    let profile = class_equipment::option(id).ok_or(Problem::UnknownOption)?;
    if let Some(class) = &wish.class {
        if !profile.classes.contains(&class.as_str()) { return Err(Problem::IncompatibleClass); }
        if wish.available.classes.locked.contains(class) { return Err(Problem::ClassLocked); }
    }
    if !profile.classes.iter().any(|class| {
        wish.class.as_deref().is_none_or(|id| id == *class) && considered.classes.contains(*class)
    }) {
        return Err(Problem::NoCompatibleClass);
    }
    match Known::read(ownership, id) {
        Known::Owned => Ok(Some(profile)),
        Known::Absent => Err(Problem::NotOwned),
        Known::Unknown => Err(Problem::OwnershipUnknown),
    }
}

/// `Err` outside is a pack mismatch. A refusal is a normal answer.
pub fn recommend(rules: &Rules, snapshot: &Snapshot, wish: &Wish) -> Result<Answer> {
    recommend_with_ownership(rules, snapshot, wish, &Ownership::new())
}

/// Uses the ownership answers read with this Inventory snapshot.
pub fn recommend_with_ownership(rules: &Rules, snapshot: &Snapshot, wish: &Wish, ownership: &Ownership) -> Result<Answer> {
    let considered = Considered::new(rules, wish);
    let equipment = specific(wish, &considered, ownership);
    let is_registered = |uid: u32, id: &str| snapshot.copies.iter().any(|c| c.kind == Kind::Weapon && c.uid == i64::from(uid) && c.item_id == id);
    let (stated, ignored): (Vec<_>, Vec<_>) = wish.weapon_skills.iter().partition(|(uid, s)| is_registered(**uid, &s.item_id));
    let weapon_skills: BTreeMap<u32, Skills> = stated.into_iter().map(|(uid, s)| (*uid, s.skills.clone())).collect();
    let ignored: Vec<u32> = ignored.into_iter().map(|(uid, _)| *uid).collect();
    let ask = |jobs: Vec<Job>, support: Option<Support>| Request {
        raid: wish.raid.clone(), plan: wish.plan, progression: wish.progression, jobs, unlocked: considered.unlocked.clone(),
        sub_aura_slots: wish.sub_aura_slots == Some(true), support,
        required_weapons: wish.required_weapons.clone(), weapon_skills: weapon_skills.clone(),
    };
    let answer = |request: Request, compared, same: Vec<String>, other_supports| -> Result<Answer> {
        let mut result = match equipment {
            Ok(_) => super::recommend(rules, snapshot, &request)?,
            Err(problem) => Err(Box::new(Refusal {
                identity: identity(rules, snapshot, &request)?,
                reason: Reason::ClassEquipment(problem),
                assets: vec![],
            })),
        };
        let confirmed = &considered.confirmed;
        let needs = result.as_mut().ok().and_then(|r| r.build.evaluation.as_mut()).map(|e| &mut e.needs);
        for a in needs.into_iter().flatten().flat_map(|n| &mut n.answers).filter(|a| a.source.kind == SourceKind::Class) {
            if confirmed.skill(&a.key) == Unlock::NotConfirmed { a.limits.push(evaluation::AnswerLimit::UnlockNotConfirmed); }
        }
        let class = |id: &String| UsedClass { id: id.clone(), unlock: confirmed.class(id) };
        let package = match (&result, &request.jobs[..]) {
            (Ok(_), [job]) => {
                let options = &rules.facts.classes[&job.id].options;
                let skills = job.skills.iter().map(|name| { let key = &options[name].source; UsedSkill { key: key.clone(), name: name.clone(), unlock: confirmed.skill(key) } }).collect();
                Some(Used { class: class(&job.id), skills })
            }
            _ => None,
        };
        let class_equipment = wish.class_equipment.as_ref().map(|choice| {
            let class = package.as_ref().map(|p| p.class.id.as_str());
            let equipped = class.zip(equipment.ok().flatten()).map(|(class, profile)| Equipped {
                profile: profile.for_class(class), ownership: Known::Owned,
            });
            // Every compatible option currently has the same evaluator inputs as an empty slot.
            // Automatic selection keeps the empty slot and exposes the unresolved/owned alternatives.
            let compatible = if matches!(choice, Selection::Automatic {}) {
                class_equipment::OPTIONS.iter().filter(|row| class.is_some_and(|id| row.classes.contains(&id)))
                    .map(|row| EquipmentCandidate { id: row.id, ownership: Known::read(ownership, row.id) }).collect()
            } else { vec![] };
            let opening = match (choice, package.as_ref(), equipped.as_ref(), &result) {
                (Selection::Specific { opening, .. }, Some(package), Some(equipped), Ok(found)) => equipped.profile.assess_opening(
                    package.class.unlock == Unlock::Confirmed, wish.plan == Plan::Normal, found.element, opening.as_ref(),
                ),
                _ => None,
            };
            Decision { choice: choice.clone(), equipped, compatible, opening }
        });
        let mut same_classes: Vec<_> = same.iter().map(class).collect();
        same_classes.sort_by_key(|c| c.unlock == Unlock::NotConfirmed);
        Ok(Answer {
            request, compared, same_classes, package, class_equipment, other_supports, result,
            sub_aura_slots_stated: wish.sub_aura_slots.is_some(), ignored_weapon_skills: ignored.clone(),
        })
    };
    // What to ask if nothing can be compared: the refusal then names what is wrong.
    let named = || -> Vec<Job> {
        let ids: Vec<_> = match (&wish.class, equipment) {
            (Some(id), _) => vec![id],
            (None, Ok(Some(profile))) => considered.classes.iter().filter(|id| profile.classes.contains(&id.as_str())).take(4).collect(),
            (None, _) => considered.classes.iter().take(4).collect(),
        };
        ids.into_iter().map(|id| Job { id: id.clone(), skills: wish.skills.clone().unwrap_or_default() }).collect()
    };
    let first_support = || wish.support.clone().or_else(|| considered.supports.first().cloned());
    let Ok(equipment) = equipment else { return answer(ask(vec![], first_support()), Compared::default(), vec![], vec![]) };
    let Some(element) = rules.encounter(&wish.raid) else { return answer(ask(named(), first_support()), Compared::default(), vec![], vec![]) };
    let raid = &rules.facts.raids[&wish.raid];
    let packages = offers(rules, wish, raid, &considered, equipment);
    let supports = match lenders(rules, wish, &considered.supports, element) {
        Ok(list) => list,
        Err(refused) => return answer(ask(named(), Some(refused)), Compared::default(), vec![], vec![]),
    };
    let mut compared = Compared { packages: packages.len(), supports: supports.len(), ..Compared::default() };
    let (Some(first), Some(lender)) = (packages.first(), supports.first()) else {
        return answer(ask(named(), first_support()), compared, vec![], vec![]);
    };

    let request = ask(vec![first.job.clone()], Some(lender.0.support.clone()));
    let assets = rules.resolve_open(rules.catalog.resolve(snapshot), &weapon_skills)?;
    let mut pool = collect(rules, &assets, element, &request);
    let jobs = packages.iter().map(|p| p.job.clone()).collect();
    let Ok(Prepared { mut catalog, inventory, .. }) = prepare(rules, &mut pool, element, &request, (jobs, vec![])) else {
        return answer(request, compared, vec![], vec![]);
    };
    (catalog.explain, catalog.quick) = (false, true);

    // Rank the packages by what they could reach with some characters, then let full searches
    // decide. Each found team shows which packages would suit it better, which are searched next.
    let mut sample = catalog.candidates(&inventory, raid, wish.plan != Plan::Normal, Some(3));
    // What this raid and strategy don't ask for mustn't decide who is compared.
    for p in &mut sample { p.tools = raid.useful(p.tools, wish.plan); }
    sample.sort_by_key(|p| (Reverse(p.tools.breadth()), p.id));
    // A front has two others at most, so a fourth character with no more than three others adds nothing.
    // Everyone else stays: leaving more out would hide the packages that suit them.
    let mut kept: Vec<Pick> = Vec::new();
    for p in sample {
        let over: BTreeSet<_> = kept.iter().filter(|k| k.tools.covers(&p.tools)).map(|k| k.actor.name.as_str()).collect();
        if over.len() < 3 { kept.push(p); }
    }
    let sample = kept;
    let count = sample.len();
    // One front of each kind is enough for the forecast.
    let mut seen = BTreeSet::new();
    let fronts: Vec<[Pick; 3]> = (0..count).flat_map(|i| (i + 1..count).flat_map(move |j| (j + 1..count).map(move |k| [i, j, k])))
        .map(|at| at.map(|i| sample[i])).filter(|f| distinct(f.iter().map(|p| p.actor.name.as_str())))
        .filter(|f| seen.insert(Summary::kind(*f, raid))).collect();
    // What all owned weapons together could open, for some class.
    let class = &rules.facts.classes[&first.job.id];
    let weapons: Vec<_> = catalog.resolved.values().map(|w| at_best(w, false)).collect();
    let weapons: Vec<&GridWeapon> = weapons.iter().map(|w| &**w).collect();
    let route = Route {
        attack: true,
        charge: weapons.iter().any(|w| catalog.supports_ca(w, true)),
        double: catalog.routes(&inventory, raid, class, &weapons).iter().any(|r| r.double),
    };
    let asked: Vec<Tools> = packages.iter().map(|p| raid.useful(p.tools, wish.plan)).collect();
    let bar = catalog.facts.actors.values().flat_map(|a| &a.skills).map(|s| s.starting_bar).max().unwrap_or(0);
    let kinds: Vec<Tools> = asked.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
    let promise = |fronts: &[[Pick; 3]]| -> Vec<Option<[i64; 9]>> {
        let of: BTreeMap<Tools, _> = kinds.iter().copied()
            .zip(spread(&kinds, |t| {
                let mut best: Option<[i64; 9]> = None;
                for f in fronts {
                    // Most fronts can't reach the best one so far, which the bound of the search tells sooner.
                    let bound = f.iter().fold(*t, |all, p| all.bound_tools(p.tools)).ceiling(raid, false, wish.plan != Plan::Normal, false, true);
                    if best.is_some_and(|b| bound[..] < b[..7]) { continue; }
                    best = best.max(Catalog::promise(raid, *f, *t, wish.plan, route, bar));
                }
                best
            })).collect();
        asked.iter().map(|a| of[a]).collect()
    };
    // One that a party takes once fits any grid as a sub weapon, so its ATK says nothing about the class.
    let hand: Vec<i64> = packages.iter().map(|p| catalog.resolved.values()
        .filter(|w| p.weapons.contains(&w.weapon_type)).map(|w| if equip_limits(w).is_empty() { w.atk as i64 } else { 0 }).max().unwrap_or(-1)).collect();
    // ATK for some members only depends on who is in front, and the package decides who is needed there.
    let by_member = !catalog.configured.is_empty() || catalog.resolved.values().flat_map(|w| &w.bonuses)
        .any(|b| b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p.starts_with("race:") || p.starts_with("users:"))));
    // Packages still worth a search, the most promising first. One with the same weapon types as a
    // searched one has to promise more than that. Before there is a team, all of them count.
    // With `ties`, those that promise the same come too.
    type Hopes = Vec<Option<[i64; 9]>>;
    let open = |hopes: &Hopes, done: &BTreeMap<usize, Option<Scout>>, least: Option<&[i64]>, ties: bool| -> Vec<usize> {
        let mut order: Vec<_> = (0..packages.len()).filter(|i| hand[*i] >= 0 && !done.contains_key(i))
            .filter(|&i| least.is_none_or(|l| hopes[i].is_some_and(|h| h[..] > *l || (h[..] == *l
                && (ties || !done.keys().any(|&d| packages[d].weapons == packages[i].weapons && hopes[d] >= hopes[i])))))).collect();
        order.sort_by_key(|&i| (Reverse(hopes[i]), Reverse(hand[i]), i));
        // Different weapon types and then different classes come before variations of one class.
        let (mut types, mut classes) = (BTreeSet::new(), BTreeSet::new());
        let (new, rest): (Vec<_>, Vec<_>) = order.into_iter().partition(|&i| types.insert((hopes[i], &packages[i].weapons)) && classes.insert(&packages[i].job.id));
        new.into_iter().chain(rest).collect()
    };
    let mut done: BTreeMap<usize, Option<Scout>> = BTreeMap::new();
    let better = |done: &BTreeMap<usize, Option<Scout>>| done.iter().filter_map(|(i, s)| Some((s.as_ref()?.priority.clone(), Reverse(*i)))).max().map(|b| b.1 .0);
    // What the sampled fronts promise, and what the front of the best team so far does.
    let sampled = promise(&fronts);
    let mut fitting = sampled.clone();
    let everyone = catalog.candidates(&inventory, raid, wish.plan != Plan::Normal, Some(usize::MAX));
    loop {
        let best = better(&done).and_then(|i| done[&i].as_ref());
        if let Some(scout) = best {
            let front: Vec<_> = scout.front.iter().filter_map(|id| everyone.iter().find(|p| p.id == id)).copied().collect();
            if let Ok(front) = <[Pick; 3]>::try_from(front) { fitting = promise(&[front]); }
        }
        let least = best.map(|s| s.priority[..9].to_vec());
        let next = |ties| {
            let [a, b] = [&fitting, &sampled].map(|hopes| open(hopes, &done, least.as_deref(), ties));
            let mut seen = BTreeSet::new();
            (0..a.len().max(b.len())).flat_map(|n| [a.get(n), b.get(n)]).flatten().copied().filter(|i| seen.insert(*i)).collect::<Vec<usize>>()
        };
        let mut batch = next(false);
        if batch.is_empty() && by_member { batch = next(true); }
        if batch.is_empty() { break; }
        if done.len() == MOST_SEARCHES { compared.left_out = true; break; }
        batch.truncate(AT_ONCE.min(MOST_SEARCHES - done.len()));
        let found = spread(&batch, |i| scout(&catalog, &inventory, &packages[*i].job, wish));
        done.extend(batch.into_iter().zip(found));
    }
    compared.packages_searched = done.len();
    let chosen = better(&done);

    // The other support summons, with the best package or, without a team, the most promising one.
    let with = |lender: &(Borrowed, Summon)| {
        let mut catalog = catalog.clone();
        catalog.borrowed = Some(lender.1.clone());
        let inventory = Inventory { support: lender.0.support.id.clone(), support_stage: lender.0.support.uncap, ..inventory.clone() };
        (catalog, inventory)
    };
    let tried: Vec<usize> = match chosen {
        Some(i) => vec![i],
        None => { let mut all: Vec<_> = done.keys().copied().collect(); all.sort_by_key(|&i| (Reverse(sampled[i]), i)); all }
    };
    let Some(&(mut main)) = tried.first() else {
        // No class has a main weapon to use, which the refusal explains.
        return answer(request, compared, vec![], vec![]);
    };
    let others: Vec<_> = supports[1..].iter().take(MOST_SUPPORTS - 1).collect();
    let results = spread(&others, |lender| { let (c, inv) = with(lender); scout(&c, &inv, &packages[main].job, wish) });
    compared.supports_searched = 1 + others.len();
    compared.left_out |= supports.len() > compared.supports_searched;
    let mut most = chosen.and_then(|i| done[&i].as_ref()).map(|s| s.priority.clone());
    let mut lender = &supports[0];
    let mut working: Vec<_> = most.iter().map(|p| (p.clone(), lender)).collect();
    for (other, scout) in others.iter().zip(results) {
        if let Some(s) = &scout { working.push((s.priority.clone(), other)); }
        if let Some(s) = scout.filter(|s| most.as_ref().is_none_or(|m| s.priority > *m)) { (most, lender) = (Some(s.priority), other); }
    }
    if most.is_some() {
        // The short search can miss more with one kind of aura or one package than with another, and
        // another package can suit another support better. So the best support of each kind and the best
        // few packages compete once more with the full one. The other packages only get the best two.
        working.sort_by(|a, b| b.0.cmp(&a.0));
        let mut kinds = BTreeSet::new();
        let finalists: Vec<_> = working.iter().map(|w| w.1).filter(|l| kinds.insert(aura_kinds(&l.1))).take(AT_ONCE).collect();
        let mut close: Vec<_> = done.iter().filter_map(|(i, s)| Some((&s.as_ref()?.priority, Reverse(*i)))).collect();
        close.sort_by(|a, b| b.cmp(a));
        let pairs: Vec<_> = close.iter().take(AT_ONCE).flat_map(|(_, i)| {
            finalists.iter().take(if i.0 == main { AT_ONCE } else { 2 }).map(move |l| (i.0, *l))
        }).collect();
        if pairs.len() > 1 {
            let full = spread(&pairs, |(i, lender)| {
                let (mut c, inv) = with(lender);
                c.quick = false;
                scout(&c, &inv, &packages[*i].job, wish)
            });
            let found: Vec<_> = pairs.iter().zip(full).filter_map(|(&(i, l), s)| Some((s?.priority, i, l))).collect();
            // The first of equals, which the short searches preferred.
            if let Some((_, i, l)) = found.iter().rev().max_by(|a, b| a.0.cmp(&b.0)) {
                lender = l;
                if *i != main {
                    main = *i;
                    // The other supports were compared with another package. Keep those that work with this one.
                    working = found.iter().filter(|f| f.1 == main).map(|f| (f.0.clone(), f.2)).collect();
                    working.sort_by(|a, b| b.0.cmp(&a.0));
                }
            }
        }
    }
    let support = Some(lender.0.support.clone());
    if most.is_some() {
        let p = &packages[main];
        let rest = working.into_iter().map(|(_, l)| l.0.support.clone()).filter(|s| Some(s) != support.as_ref()).take(MOST_OTHERS).collect();
        return answer(ask(vec![p.job.clone()], support), compared, p.others.clone(), rest);
    }

    // No team. Only say that nothing works if that holds for everything available.
    let mut classes = BTreeSet::new();
    let (each, more): (Vec<_>, Vec<_>) = tried.iter().partition(|&&i| classes.insert(&packages[i].job.id));
    let jobs = each.into_iter().chain(more).take(4).map(|&i| packages[i].job.clone()).collect();
    let mut answer = answer(ask(jobs, support), compared, vec![], vec![])?;
    if let Err(refusal) = &mut answer.result {
        if let Reason::NoTeam(why) = &mut refusal.reason {
            let possible = supports.iter().any(|lender| {
                let (catalog, inventory) = with(lender);
                spread(&packages, |p| catalog.feasible(&Inventory { jobs: vec![p.job.clone()], ..inventory.clone() }, raid, wish.plan != Plan::Normal, wish.plan))
                    .into_iter().any(|works| works)
            });
            answer.compared.left_out = possible;
            if possible { refusal.reason = Reason::SearchLimited(std::mem::take(why)); }
        }
    }
    Ok(answer)
}

/// What the player can be asked about. It says nothing about what an account has.
#[derive(Debug, Serialize)]
pub struct Choices {
    pub classes: Vec<ClassChoice>,
    pub skills: Vec<SkillChoice>,
    pub class_equipment: &'static [OptionProfile],
    pub supports: Vec<SupportChoice>,
    /// The skills that can be stated, by weapon.
    pub weapon_skills: BTreeMap<String, Vec<Choice>>,
}

#[derive(Debug, Serialize)]
pub struct ClassChoice {
    pub id: String,
    pub name: String,
    pub weapons: Vec<String>,
    pub own: Vec<String>,
    /// Keys of the skills it can equip.
    pub options: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SkillChoice {
    pub key: String,
    pub name: String,
    /// The evaluation reads something this skill does. The others never change a team.
    pub counts: bool,
}

#[derive(Debug, Serialize)]
pub struct SupportChoice {
    pub id: String,
    pub name: String,
    pub element: Element,
    pub uncaps: Vec<u32>,
    /// Never `never`: those aren't listed.
    pub lending: Lending,
}

pub fn choices(rules: &Rules) -> Choices {
    let mut skills = BTreeMap::new();
    let foes = [Element::Fire, Element::Water, Element::Earth, Element::Wind, Element::Light, Element::Dark];
    let mut classes: Vec<_> = rules.facts.classes.iter().map(|(id, c)| {
        for (name, s) in &c.options {
            skills.entry(s.source.clone()).or_insert_with(|| SkillChoice {
                key: s.source.clone(), name: name.clone(),
                counts: foes.iter().any(|foe| Tools::read(std::iter::once(s), *foe) != Tools::default()),
            });
        }
        let mut weapons = c.weapons.clone();
        weapons.dedup();
        ClassChoice { id: id.clone(), name: c.name.clone(), weapons, own: c.own.iter().map(|s| s.name.clone()).collect(),
            options: c.options.values().map(|s| s.source.clone()).collect() }
    }).collect();
    classes.sort_by(|a, b| (row(&a.id), &a.id).cmp(&(row(&b.id), &b.id)));
    let mut supports: Vec<_> = rules.supports().filter_map(|(id, name, element, uncaps)| {
        let uncaps: Vec<_> = uncaps.into_iter().filter(|uncap| borrow(rules, Some(&Support { id: id.into(), uncap: *uncap }), element).is_ok()).collect();
        (!uncaps.is_empty()).then(|| SupportChoice { id: id.into(), name: name.into(), element, uncaps, lending: lending(id) })
    }).collect();
    supports.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    Choices {
        classes, skills: skills.into_values().collect(), supports,
        class_equipment: class_equipment::OPTIONS,
        weapon_skills: rules.stated_skills().map(|(id, list)| (id.into(), list.into_iter().cloned().collect())).collect(),
    }
}

#[cfg(test)]
mod tests;
