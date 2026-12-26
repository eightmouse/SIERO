//! What a raid asks for and when, and which abilities of a finished team fit. It only explains:
//! nothing here is read by the search or changes a rank. See docs/encounter-needs.md.
//!
//! It says what fits. That an ability is ready at a trigger, lands or is enough in battle isn't
//! known, and no field claims it.
use super::evaluation::{AnswerLimit, Combine, GoalKind, NeedConditionKind, NeedFit, NeedLimit, NeedsCoverage, Source, SourceKind, TriggerKind, Unit, Within,
    Check, CheckKind};
use super::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

/// The `meta` row with the evidence.
pub(super) const KEY: &str = "encounter_timing";
const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum State { Present, Unpublished, NotAcquired, Conflicting, NotCalculated }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Immunity { Immune, NotImmune, Varies, Unknown }

#[derive(Deserialize)]
pub(super) struct Evidence {
    version: u32,
    built_at: String,
    raids: BTreeMap<String, Raid>,
    skills: BTreeMap<String, Skill>,
}
#[derive(Deserialize)]
struct Raid {
    state: State,
    #[serde(default)]
    enemies: Vec<Enemy>,
}
#[derive(Deserialize)]
struct Enemy {
    phase: Option<u32>,
    #[serde(default)]
    immunities: Vec<Immune>,
    #[serde(default)]
    triggers: Vec<At>,
    #[serde(default)]
    specials: Vec<Special>,
    #[serde(default)]
    standing: Vec<Ask>,
}
#[derive(Deserialize)]
struct Immune { effect: String, state: Immunity }
#[derive(Deserialize)]
struct At { at: When, special: Option<String>, text: Option<String> }
#[derive(Deserialize)]
struct When { kind: TriggerKind, value: Option<f64>, from: Option<f64>, to: Option<f64> }
#[derive(Deserialize)]
struct Special { name: String, cancel: Option<Ask> }
/// What the page states as a goal.
#[derive(Deserialize)]
struct Ask {
    state: State,
    within: Option<Within>,
    combine: Option<Combine>,
    #[serde(default)]
    goals: Vec<Aim>,
    text: Option<String>,
}
#[derive(Clone, PartialEq, Deserialize)]
struct Aim {
    kind: GoalKind,
    amount: Option<f64>,
    times: Option<f64>,
    status: Option<String>,
    /// The type of skill for `skill_use`.
    skill: Option<String>,
}
#[derive(Deserialize)]
struct Skill {
    #[serde(default)]
    gives: Vec<Gift>,
    cooldown: Option<Cooldown>,
    conditions: Option<Conditions>,
}
#[derive(Deserialize)]
struct Gift {
    kind: GoalKind,
    amount: Option<f64>,
    #[serde(default)]
    statuses: Vec<String>,
    skill: Option<String>,
    /// The character level it comes with, if the ability doesn't have it from the start.
    level: Option<u32>,
}
#[derive(Deserialize)]
struct Cooldown {
    state: State,
    #[serde(default)]
    steps: Vec<Step>,
    initial_wait: Option<u32>,
    #[serde(default)]
    once: bool,
    #[serde(default)]
    linked: bool,
}
#[derive(Deserialize)]
struct Step { level: u32, turns: u32 }
#[derive(Deserialize)]
struct Conditions {
    state: State,
    #[serde(default)]
    list: Vec<NeedCondition>,
}

impl Evidence {
    /// Evidence of another build or form is no evidence.
    pub(super) fn read(json: &str, built_at: &str) -> Option<Self> {
        serde_json::from_str::<Self>(json).ok().filter(|e| e.version == VERSION && e.built_at == built_at)
    }
    pub(super) fn skills(&self) -> impl Iterator<Item = &String> { self.skills.keys() }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Need {
    pub key: String,
    pub within: Within,
    /// Separate occasions. Empty if SIERO doesn't know when it comes.
    pub triggers: Vec<Trigger>,
    /// The foe's action it answers.
    pub answers_to: Option<String>,
    pub clause: Option<String>,
    pub combine: Combine,
    pub goals: Vec<Goal>,
    /// The index in `checks` of the same requirement.
    pub check: Option<usize>,
    pub fit: NeedFit,
    /// Whether the abilities with conditions would close the gap. `None` if there are none.
    pub with_conditions: Option<bool>,
    /// Whether it still fits without any single ability. `None` if it isn't enough or that can't be said.
    pub spare: Option<bool>,
    pub answers: Vec<Answer>,
    pub limits: Vec<NeedLimit>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trigger {
    pub kind: TriggerKind,
    /// HP in percent.
    pub value: Option<f64>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub phase: Option<u32>,
    pub text: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Goal {
    pub kind: GoalKind,
    /// The type of skill for `skill_use`: damage, debuff, buff or healing.
    pub skill: Option<String>,
    pub amount: Option<f64>,
    pub unit: Option<Unit>,
    pub times: Option<f64>,
    pub status: Option<String>,
    /// What the abilities that count have together.
    pub listed: Option<f64>,
    pub reached: Option<bool>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answer {
    #[serde(skip)]
    pub(super) key: String,
    pub source: Source,
    pub amount: Option<f64>,
    pub unit: Option<Unit>,
    pub cooldown: Option<u32>,
    pub ready_in: Option<u32>,
    pub once: Option<bool>,
    pub linked: Option<bool>,
    pub conditions: Vec<NeedCondition>,
    pub counts: bool,
    pub essential: Option<bool>,
    pub also_for: Vec<String>,
    pub immune_statuses: Vec<String>,
    pub limits: Vec<AnswerLimit>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NeedCondition {
    pub kind: NeedConditionKind,
    pub text: Option<String>,
    pub amount: Option<f64>,
}

/// One ability of the MC or the front row.
pub(super) struct Has {
    pub key: String,
    pub source: Source,
    /// The level it is evaluated with, and whether the player confirmed it.
    pub level: Option<(u32, bool)>,
    /// Whether the ability itself is known to be there.
    pub unlocked: bool,
    /// Whether the ranking takes it as there.
    pub assumed: bool,
    pub base: Option<Base>,
}

/// The part of an ability without any condition, as the composition facts read it.
pub(super) struct Base { pub hits: u16, pub debuffs: Vec<String>, pub dispel: bool }

/// The name the composition facts use for a status.
fn plain(status: &str) -> String {
    let name = status.split(" (").next().unwrap_or_default().to_lowercase().replace(" lowered", " down");
    name.replace("double attack rate", "da").replace("triple attack rate", "ta").replace("debuff resistance", "debuff res.")
}
impl Base {
    /// The share of this part alone.
    fn of(&self, aim: &Aim, full: &Share) -> Option<Share> {
        use GoalKind as G;
        let amount = |n: f64| (n > 0.).then(|| Share { amount: n, ..Share::default() });
        match aim.kind {
            G::HitCount | G::SkillHits => amount(f64::from(self.hits)),
            G::Dispel => amount(if self.dispel { 1. } else { 0. }),
            G::SkillUse => amount(1.),
            G::DebuffsLanded | G::SpecificDebuff => {
                let known = |s: &String| self.debuffs.iter().any(|d| plain(s).contains(d.as_str()));
                let statuses: BTreeSet<_> = full.statuses.iter().filter(|s| known(s)).cloned().collect();
                (!statuses.is_empty()).then(|| Share { amount: statuses.len() as f64, statuses, immune: full.immune.clone(), unsure: full.unsure })
            }
            _ => None,
        }
    }
}

fn compared(kind: GoalKind) -> Option<Unit> {
    use GoalKind as G;
    Some(match kind {
        G::HitCount | G::SkillHits => Unit::Hits,
        G::DebuffsLanded | G::SpecificDebuff => Unit::Statuses,
        G::Dispel | G::SkillUse => Unit::Skills,
        _ => return None,
    })
}
fn unit(kind: GoalKind) -> Option<Unit> {
    use GoalKind as G;
    compared(kind).or(match kind {
        G::Damage | G::SkillDamage | G::CaDamage | G::OneHitDamage => Some(Unit::Damage),
        G::NormalHits => Some(Unit::Hits),
        _ => None,
    })
}

/// What an ability gives towards a goal: a number, or statuses that overlap with those of others.
#[derive(Default, Clone)]
struct Share { amount: f64, statuses: BTreeSet<String>, immune: BTreeSet<String>, unsure: bool }

fn share(skill: &Skill, level: Option<u32>, aim: &Aim, immunity: &BTreeMap<String, Immunity>) -> Option<Share> {
    use GoalKind as G;
    compared(aim.kind)?;
    let mut s = Share::default();
    let mut any = false;
    for g in skill.gives.iter().filter(|g| g.level.is_none_or(|from| level.is_some_and(|l| l >= from))) {
        let fits = match aim.kind {
            G::HitCount | G::SkillHits => matches!(g.kind, G::HitCount | G::SkillHits),
            G::DebuffsLanded | G::SpecificDebuff => matches!(g.kind, G::DebuffsLanded | G::SpecificDebuff),
            G::SkillUse => g.kind == G::SkillUse && (aim.skill.is_none() || aim.skill == g.skill),
            kind => g.kind == kind,
        };
        if !fits { continue; }
        if matches!(aim.kind, G::DebuffsLanded | G::SpecificDebuff) {
            for status in &g.statuses {
                let name = status.to_lowercase();
                if aim.kind == G::SpecificDebuff && aim.status.as_ref().is_none_or(|w| w.to_lowercase() != name) { continue; }
                any = true;
                match immunity.get(&name) {
                    Some(Immunity::Immune) => { s.immune.insert(status.clone()); }
                    Some(Immunity::NotImmune) => { s.statuses.insert(name); }
                    _ => { s.unsure = true; s.statuses.insert(name); }
                }
            }
        } else {
            any = true;
            // One use is one skill, whatever types it has.
            s.amount = if aim.kind == G::SkillUse { 1. } else { s.amount + g.amount.unwrap_or(1.) };
        }
    }
    any.then(|| { if !s.statuses.is_empty() { s.amount = s.statuses.len() as f64; } s })
}

/// What these shares have together. Statuses count once.
fn together<'a>(shares: impl Iterator<Item = &'a Share>) -> f64 {
    let (mut sum, mut statuses) = (0., BTreeSet::new());
    for s in shares {
        if s.statuses.is_empty() { sum += s.amount; } else { statuses.extend(&s.statuses); }
    }
    sum + statuses.len() as f64
}

/// Whether the goals are met as far as they can be compared. `None` if that can't be said.
fn met(combine: Combine, reached: &[Option<bool>]) -> Option<bool> {
    let (yes, no) = (reached.contains(&Some(true)), reached.contains(&Some(false)));
    let all = !reached.is_empty() && reached.iter().all(|r| *r == Some(true));
    let none = !reached.is_empty() && reached.iter().all(|r| *r == Some(false));
    match combine {
        _ if all => Some(true),
        _ if none => Some(false),
        Combine::Any if yes => Some(true),
        Combine::All if no => Some(false),
        _ => None,
    }
}

struct Open<'a> {
    ask: &'a Ask,
    key: String,
    answers_to: Option<String>,
    triggers: Vec<Trigger>,
    immunity: BTreeMap<String, Immunity>,
}

fn slug(text: &str) -> String {
    let parts: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(str::to_lowercase).collect();
    parts.join("-")
}

/// The conditions of a raid, the same one of several phases only once.
fn open(raid: &Raid) -> Vec<Open<'_>> {
    let mut list: Vec<Open> = Vec::new();
    for enemy in &raid.enemies {
        let mut immunity = BTreeMap::new();
        for i in &enemy.immunities { immunity.insert(i.effect.to_lowercase(), i.state); }
        let asks = enemy.specials.iter().filter_map(|s| Some((Some(&s.name), s.cancel.as_ref()?))).chain(enemy.standing.iter().map(|a| (None, a)));
        for (special, ask) in asks.filter(|(_, a)| !matches!(a.state, State::Unpublished | State::NotAcquired)) {
            let triggers: Vec<_> = match special {
                None => vec![Trigger { kind: TriggerKind::Standing, value: None, from: None, to: None, phase: enemy.phase, text: None }],
                Some(name) => enemy.triggers.iter().filter(|t| t.special.as_ref() == Some(name)).map(|t| Trigger {
                    kind: t.at.kind, value: t.at.value, from: t.at.from, to: t.at.to, phase: enemy.phase,
                    text: t.text.clone().filter(|_| t.at.kind == TriggerKind::Other),
                }).collect(),
            };
            let same = list.iter_mut().find(|o| o.answers_to.as_ref() == special && o.ask.goals == ask.goals && o.ask.text == ask.text
                && o.ask.within == ask.within && o.ask.combine == ask.combine);
            if let Some(o) = same {
                for t in triggers { if !o.triggers.contains(&t) { o.triggers.push(t); } }
                let names: BTreeSet<String> = o.immunity.keys().chain(immunity.keys()).cloned().collect();
                for n in names {
                    let (a, b) = (o.immunity.get(&n).copied(), immunity.get(&n).copied());
                    // A phase that states nothing doesn't lift an immunity, and doesn't confirm that there is none.
                    let both = match (a, b) {
                        _ if a == b => continue,
                        (Some(Immunity::Immune), None) | (None, Some(Immunity::Immune)) => Immunity::Immune,
                        (Some(_), Some(_)) => Immunity::Varies,
                        _ => Immunity::Unknown,
                    };
                    o.immunity.insert(n, both);
                }
                continue;
            }
            let base = special.map_or("standing".to_string(), |n| slug(n));
            let taken = list.iter().filter(|o| o.key == base || o.key.strip_prefix(&base).and_then(|r| r.strip_prefix('-')).is_some_and(|r| r.parse::<u32>().is_ok())).count();
            let key = if taken == 0 { base } else { format!("{base}-{}", taken + 1) };
            list.push(Open { ask, key, answers_to: special.cloned(), triggers, immunity: immunity.clone() });
        }
    }
    list
}

/// One ability with what it gives to each goal. `full` also has the parts whose conditions weren't read.
struct Entry<'a> { has: &'a Has, skill: &'a Skill, shares: Vec<Option<Share>>, full: Vec<Option<Share>>, counts: bool, order: u8, limits: Vec<AnswerLimit> }

impl Entry<'_> {
    fn amount(&self) -> f64 { self.shares.iter().flatten().map(|s| s.amount).fold(0., f64::max) }
    fn cooldown(&self) -> Option<u32> {
        let c = self.skill.cooldown.as_ref().filter(|c| c.state == State::Present)?;
        match self.has.level {
            Some((level, _)) => c.steps.iter().filter(|s| s.level <= level).max_by_key(|s| s.level).map(|s| s.turns),
            // Without a level only a cooldown that never changes is known.
            None => match &c.steps[..] { [only] => Some(only.turns), _ => None },
        }
    }
}

fn entries<'a>(evidence: &'a Evidence, team: &'a [Has], o: &Open) -> Vec<Entry<'a>> {
    let mut list: Vec<Entry> = team.iter().filter_map(|has| {
        let skill = evidence.skills.get(&has.key)?;
        let full: Vec<_> = o.ask.goals.iter().map(|g| share(skill, has.level.map(|l| l.0), g, &o.immunity)).collect();
        if full.iter().all(Option::is_none) { return None; }
        let read = skill.conditions.as_ref().filter(|c| c.state == State::Present);
        let (conditional, helps) = (read.is_some_and(|c| !c.list.is_empty()), full.iter().flatten().any(|s| s.amount > 0.));
        // Unread conditions mostly belong to an extra part. The part the facts read has none.
        let base = has.base.as_ref().filter(|_| read.is_none()).map(|b| o.ask.goals.iter().zip(&full)
            .map(|(g, f)| b.of(g, f.as_ref()?)).collect::<Vec<_>>()).filter(|list| list.iter().any(Option::is_some));
        let (known, shares) = (read.is_some() || base.is_some(), base.unwrap_or_else(|| full.clone()));
        let mut limits = Vec::new();
        let mut add = |on: bool, limit| if on { limits.push(limit); };
        // These hold even if the number of turns wasn't read.
        let cooldown = skill.cooldown.as_ref();
        add(!helps, AnswerLimit::FoeImmune);
        add(shares.iter().flatten().any(|s| s.unsure), AnswerLimit::ImmunityNotKnown);
        add(conditional, AnswerLimit::HasCondition);
        add(read.is_none(), AnswerLimit::ConditionsNotRead);
        add(!has.unlocked, AnswerLimit::UnlockNotConfirmed);
        add(cooldown.is_some_and(|c| c.initial_wait.is_some_and(|n| n > 0)), AnswerLimit::DelayedAtStart);
        add(cooldown.is_some_and(|c| c.once), AnswerLimit::OneUse);
        add(cooldown.is_some_and(|c| c.linked), AnswerLimit::LinkedCooldown);
        add(has.level.is_some_and(|l| !l.1), AnswerLimit::LevelAssumed);
        let order = if !helps { 3 } else if conditional { 1 } else if !known || !has.assumed { 2 } else { 0 };
        let mut e = Entry { has, skill, shares, full, counts: order == 0, order, limits };
        let single = cooldown.is_some_and(|c| c.once && c.state == State::Present);
        if e.cooldown().is_none() && !single { e.limits.insert(0, AnswerLimit::CooldownNotKnown); }
        Some(e)
    }).collect();
    list.sort_by_key(|e| (e.order, Reverse((e.amount() * 100.) as i64), e.cooldown().unwrap_or(u32::MAX), e.has.source.kind, e.has.source.position, e.has.key.clone()));
    // Linked abilities can't all be used in one turn. Only the first of a character counts.
    let mut linked = BTreeSet::new();
    for e in list.iter_mut().filter(|e| e.counts && e.limits.contains(&AnswerLimit::LinkedCooldown)) {
        if !linked.insert((e.has.source.kind, e.has.source.position)) { e.counts = false; }
    }
    list
}

/// The check of the ranking's facts that means the same requirement.
fn check(o: &Open, checks: &[Check]) -> Option<usize> {
    use {CheckKind as C, GoalKind as G};
    let standing = o.answers_to.is_none();
    let of = |kind: GoalKind, amount: Option<f64>| checks.iter().position(|c| match (c.kind, kind) {
        (C::SkillHits, G::HitCount) | (C::Debuffs, G::DebuffsLanded) | (C::ChargeAttackDamage, G::CaDamage) => !standing && c.needed == amount,
        (C::SkillHitsInOneTurn, G::SkillHits | G::HitCount) | (C::DebuffsInOneTurn, G::DebuffsLanded) | (C::DispelsInOneTurn, G::Dispel) => standing && c.needed == amount,
        (C::ChargeAttacksOrSkillsInOneTurn, G::CaCount | G::SkillUse) | (C::NormalOrSkillHitsInOneTurn, G::NormalHits | G::SkillHits) => standing,
        _ => false,
    });
    o.ask.goals.iter().find_map(|g| of(g.kind, g.amount))
        .or_else(|| checks.iter().position(|c| standing && c.kind == C::UnreadRequirement))
}

fn need(evidence: &Evidence, team: &[Has], o: &Open, checks: &[Check]) -> Need {
    let goals = &o.ask.goals;
    let combine = o.ask.combine.unwrap_or(if goals.len() > 1 { Combine::NotStated } else { Combine::Any });
    let list = entries(evidence, team, o);
    let totals = |full: bool, uses: &dyn Fn(usize, &Entry) -> bool| -> Vec<(Option<f64>, Option<bool>)> {
        goals.iter().enumerate().map(|(g, aim)| {
            if compared(aim.kind).is_none() { return (None, None); }
            let sum = together(list.iter().enumerate().filter(|(n, e)| uses(*n, e)).filter_map(|(_, e)| if full { &e.full } else { &e.shares }[g].as_ref()));
            (Some(sum), aim.amount.or((aim.kind == GoalKind::SpecificDebuff).then_some(1.)).map(|n| sum >= n))
        }).collect()
    };
    let result = |full: bool, uses: &dyn Fn(usize, &Entry) -> bool| met(combine, &totals(full, uses).iter().map(|t| t.1).collect::<Vec<_>>());
    let now = totals(false, &|_, e| e.counts);
    // Whether it would be enough if every unread part worked. Only then can't it be said.
    let open = result(true, &|_, e| e.counts || e.order == 2) == Some(true);
    let fit = if goals.is_empty() { NeedFit::NotRead }
        else if goals.iter().all(|g| compared(g.kind).is_none()) { NeedFit::NotCalculated }
        else if list.iter().any(|e| e.counts) {
            match result(false, &|_, e| e.counts) { Some(true) => NeedFit::EnoughListed, Some(false) if !open => NeedFit::Short, _ => NeedFit::SomeListed }
        }
        else if list.iter().any(|e| e.order == 2) { NeedFit::SomeListed }
        else if list.iter().any(|e| e.order == 1) { NeedFit::OnlyWithConditions }
        else { NeedFit::NoneListed };
    let enough = fit == NeedFit::EnoughListed;
    // Both follow the whole need: whether it stays enough without one ability.
    let essential: Vec<Option<bool>> = (0..list.len()).map(|n| {
        if !enough || !list[n].counts { return None; }
        if result(false, &|m, e| e.counts && m != n) == Some(true) { return Some(false); }
        // Unread parts of the others may be enough. Then it can't be said.
        (result(true, &|m, e| (e.counts || e.order == 2) && m != n) != Some(true)).then_some(true)
    }).collect();
    let spare = if !enough { None } else if essential.contains(&Some(true)) { Some(false) }
        else { list.iter().zip(&essential).all(|(e, s)| !e.counts || s.is_some()).then_some(true) };
    let with_conditions = (matches!(fit, NeedFit::Short | NeedFit::OnlyWithConditions) && list.iter().any(|e| e.order == 1)).then(|| result(true, &|_, e| e.order < 3)).flatten();

    let has = |kinds: &[GoalKind]| goals.iter().any(|g| kinds.contains(&g.kind));
    let mut limits = vec![NeedLimit::TimingNotVerified];
    let mut add = |on: bool, limit| if on { limits.push(limit); };
    add(has(&[GoalKind::DebuffsLanded, GoalKind::SpecificDebuff]), NeedLimit::LandingNotVerified);
    add(o.triggers.is_empty(), NeedLimit::TriggerNotStated);
    add(goals.len() > 1 && combine == Combine::NotStated, NeedLimit::CombinationNotStated);
    add(has(&[GoalKind::HitCount, GoalKind::DebuffsLanded]), NeedLimit::CountingNotStated);
    add(true, NeedLimit::OtherWaysNotCounted);

    Need {
        key: o.key.clone(), within: o.ask.within.unwrap_or(Within::NotStated), triggers: o.triggers.clone(), answers_to: o.answers_to.clone(),
        clause: o.ask.text.clone(), combine, check: check(o, checks), fit, with_conditions, spare, limits,
        goals: goals.iter().zip(&now).map(|(g, (listed, reached))| Goal {
            kind: g.kind, skill: g.skill.clone(), amount: g.amount, unit: unit(g.kind), times: g.times, status: g.status.clone(), listed: *listed, reached: *reached,
        }).collect(),
        answers: list.iter().zip(&essential).map(|(e, essential)| {
            let cooldown = e.skill.cooldown.as_ref();
            // An unread cooldown can confirm these, and never rule them out.
            let stated = |is: fn(&Cooldown) -> bool| cooldown.filter(|c| c.state == State::Present || is(c)).map(is);
            // The goal it gives most to.
            let best = e.shares.iter().zip(goals).filter_map(|(s, g)| Some((s.as_ref()?, g))).reduce(|a, b| if b.0.amount > a.0.amount { b } else { a });
            Answer {
                key: e.has.key.clone(), source: e.has.source.clone(), amount: best.as_ref().map(|b| b.0.amount), unit: best.and_then(|b| compared(b.1.kind)),
                cooldown: e.cooldown(), ready_in: cooldown.and_then(|c| c.initial_wait), once: stated(|c| c.once), linked: stated(|c| c.linked),
                conditions: e.skill.conditions.as_ref().map_or(vec![], |c| c.list.clone()), counts: e.counts, essential: *essential, also_for: vec![],
                immune_statuses: e.shares.iter().flatten().flat_map(|s| s.immune.iter().cloned()).collect::<BTreeSet<_>>().into_iter().collect(),
                limits: e.limits.clone(),
            }
        }).collect(),
    }
}

/// For a finished team. `evidence` is missing if the catalog has none.
pub(super) fn explain(evidence: Option<&Evidence>, raid: &str, team: &[Has], checks: &[Check]) -> (NeedsCoverage, Vec<Need>) {
    let Some(evidence) = evidence else { return (NeedsCoverage::NoEvidence, vec![]) };
    let Some(raid) = evidence.raids.get(raid).filter(|r| r.state != State::NotAcquired) else { return (NeedsCoverage::RaidNotRead, vec![]) };
    let asked = open(raid);
    let unsure = |s: State| matches!(s, State::NotCalculated | State::Conflicting);
    let coverage = if unsure(raid.state) || asked.iter().any(|o| unsure(o.ask.state)) { NeedsCoverage::Partial }
        else if asked.is_empty() { NeedsCoverage::None } else { NeedsCoverage::Read };
    let mut needs: Vec<Need> = asked.iter().map(|o| need(evidence, team, o, checks)).collect();
    let mut uses: BTreeMap<(SourceKind, Option<usize>, Option<String>), Vec<String>> = BTreeMap::new();
    let id = |s: &Source| (s.kind, s.position, s.ability.clone());
    for n in &needs { for a in &n.answers { uses.entry(id(&a.source)).or_default().push(n.key.clone()); } }
    for n in &mut needs { for a in &mut n.answers { a.also_for = uses[&id(&a.source)].iter().filter(|k| **k != n.key).cloned().collect(); } }
    (coverage, needs)
}

#[cfg(test)]
mod tests;
