//! What single pieces of equipment and front characters do for a finished team. The team is ranked again with one place
//! empty, with another owned copy in it, or with the piece in another state. Everything else stays,
//! and so it does when a front character is replaced. Nothing here searches for another team.

use super::evaluation::{Domain, Unit};
use super::*;
use rusqlite::OptionalExtension;
use std::cmp::Reverse;

/// What a weapon does to the party that no number here has. A comparison with one of these on either
/// side is incomplete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Drawback {
    /// Every copy has a drawback of its own, rolled at random. Nobody stated which. The weapon counts without it.
    CopyDrawbackNotStated,
    /// The skill text names a cost that no rule evaluates. The boost that comes with it isn't counted.
    CostNotEvaluated,
}

/// Series whose every copy has a rolled drawback (gbf.wiki, Befoulments). The catalog can't hold it.
pub(crate) const ROLLED_DRAWBACK: [&str; 1] = ["odious"];

pub(crate) fn drawbacks(w: &GridWeapon) -> Vec<Drawback> {
    let rolled = w.series.as_deref().is_some_and(|s| ROLLED_DRAWBACK.contains(&s));
    let cost = w.bonuses.iter().any(|b| b.condition.as_deref().is_some_and(|c| c.split(';').any(|p| p.starts_with("cost:"))));
    [(rolled, Drawback::CopyDrawbackNotStated), (cost, Drawback::CostNotEvaluated)].into_iter().filter(|d| d.0).map(|d| d.1).collect()
}

/// The same from the catalog alone, for a weapon of any element. Skills to choose from say nothing here.
pub(crate) fn drawbacks_of(game: &Connection, id: &str) -> rusqlite::Result<Vec<Drawback>> {
    let series: Option<String> = game.query_row("SELECT series FROM weapons WHERE id=?1", [id], |r| r.get(0)).optional()?.flatten();
    let mut texts = game.prepare_cached("SELECT description FROM weapon_skills WHERE weapon_id=?1 AND description IS NOT NULL")?;
    let texts: Vec<String> = texts.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let rolled = series.is_some_and(|s| ROLLED_DRAWBACK.contains(&s.as_str()));
    let cost = texts.iter().any(|t| crate::skill_text::cost(t).is_some());
    Ok([(rolled, Drawback::CopyDrawbackNotStated), (cost, Drawback::CostNotEvaluated)].into_iter().filter(|d| d.0).map(|d| d.1).collect())
}

/// The team after the change, next to the one that was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// SIERO finds no working team after this one change. A search for another team might.
    NoTeam,
    /// It works with another plan only, so ATK can't be compared.
    OtherStrategy,
    Weaker,
    /// Nothing that the ranking compares changes by 0.1 or more.
    Same,
    Stronger,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Judged {
    pub result: Verdict,
    /// The attack plan it works with instead, as in `Build::strategy`. Only with `OtherStrategy`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strategy: Option<&'static str>,
    /// Missing without a team.
    pub change: Option<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    /// Percent of the ATK forecast the ranking uses. It isn't damage. Missing with another plan.
    pub attack: Option<f64>,
    /// Percentage points of the HP boost.
    pub hp: f64,
    /// The first thing in the ranking that differs. Only with `Weaker` and `Stronger`.
    pub decided_by: Option<Criterion>,
    /// What else in the ranking differs, the most important first. `attack` and `hp` have their own
    /// fields. Empty with another plan.
    pub differs: Vec<Differs>,
    /// Only what changes.
    pub totals: Vec<Moved>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Differs {
    pub what: Criterion,
    pub better: bool,
}

/// What the ranking compares, the most important first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Criterion {
    /// Ways to meet the raid's demands that the team has tools for.
    RaidRoutes,
    RaidHits,
    /// Debuffs and buff removal the raid asks for.
    RaidChecks,
    /// Whether tools for the attack plan work together.
    PlanAssist,
    /// Front characters with a tool the raid or the plan uses.
    Contributors,
    /// Whether the equipment supports the attack plan. It comes before ATK.
    PlanSupport,
    /// Whether the team has both.
    ProtectionAndHealing,
    /// How many tools support the attack plan.
    PlanDepth,
    /// Charge bar gain, or attacks that hit several times.
    PlanResource,
    Attack,
    /// Only if ATK is equal.
    Hp,
    /// Only if ATK and the HP modifier are equal.
    FlatHp,
}

impl Criterion {
    /// By place in `Summary::evaluate_for`.
    fn of(place: usize) -> Self {
        [Self::RaidRoutes, Self::RaidHits, Self::RaidChecks, Self::PlanAssist, Self::Contributors, Self::PlanSupport,
            Self::ProtectionAndHealing, Self::PlanDepth, Self::PlanResource, Self::Attack, Self::Hp, Self::FlatHp][place]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moved {
    pub domain: Domain,
    pub unit: Unit,
    pub from: f64,
    pub to: f64,
}

/// One selected piece.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Worth<Id> {
    /// Missing for the main weapon and the main summon. No team goes without them.
    pub without: Option<Judged>,
    /// The best ones, each a different item.
    pub alternatives: Vec<(Id, Judged)>,
    /// Other items that could go there. All of them were compared.
    pub compared: usize,
    /// Other items that an equip limit keeps out of this place, and the weapons of the team it is about.
    pub kept_out: (usize, Vec<(EquipRule, u32)>),
    /// The same piece in the other state that was given for it.
    pub other_state: Option<Judged>,
}

/// Another front character.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Member {
    pub id: String,
    pub judged: Judged,
    pub tools: ToolChange,
}

/// Tools that the evaluation reads, against the character who is replaced.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ToolChange {
    /// Those only the other one has, or has more of.
    pub gains: Vec<Domain>,
    pub loses: Vec<Domain>,
}

/// Who could stand in one front place.
pub(super) struct Others {
    /// The best ones.
    pub best: Vec<Member>,
    /// How many were compared.
    pub compared: usize,
    /// Other versions of characters who are in the team.
    pub kept_out: usize,
}

/// Everything about a finished team, by position.
pub(super) struct TeamWorth {
    pub weapons: Vec<Worth<u32>>,
    pub summons: BTreeMap<usize, Worth<String>>,
    pub front: Vec<Others>,
}

/// How many alternatives a piece lists.
const LISTED: usize = 3;
/// A summon that is nothing, for an empty place.
const NOTHING: &str = "";
/// Marks the ID of a summon in another state.
const OTHER_STATE: char = '\u{1}';

/// The finished team, by the copies it was ranked with.
pub(super) struct Finished<'a> {
    pub raid: &'a str,
    pub job: Job,
    pub ca: bool,
    pub plan: Plan,
    pub build: &'a Build,
    /// By position. A variant has its own UID.
    pub weapons: Vec<u32>,
    /// By position, the same weapon in another state.
    pub weapon_states: BTreeMap<usize, (GridWeapon, Option<progression::Configured>)>,
    pub summon_states: BTreeMap<usize, Summon>,
}

#[derive(Clone)]
struct Fixed<'a> {
    raid: &'a Encounter,
    class: &'a Class,
    front: [Pick<'a>; 3],
    summary: Summary,
    paired: [bool; 2],
    ca: bool,
    plan: Plan,
    strategy: Strategy,
    rank: Priority,
    totals: Vec<(Domain, f64)>,
}

/// The finished team, ready to be ranked again.
struct Seated<'a> {
    fixed: Fixed<'a>,
    gear: Gear<'a>,
    grid: Vec<Piece<'a>>,
    summons: Vec<&'a str>,
    copies: BTreeMap<u32, &'a CopyState>,
    bench: Vec<&'a str>,
    mc: Tools,
}

impl Catalog {
    /// Every weapon and own summon of the team, by position. `None` if the team can't be put together
    /// again as it was ranked.
    pub(super) fn worth(&self, inv: &Inventory, team: &Finished) -> Option<TeamWorth> {
        let mut all = self.clone();
        all.summons.insert(NOTHING.into(), Summon { name: String::new(), stage: 0, atk: 0., main: vec![], sub: vec![] });
        for (n, s) in &team.summon_states {
            all.summons.insert(format!("{}{OTHER_STATE}", team.build.selections.summons[*n].id), s.clone());
        }
        let mut states = BTreeMap::new();
        let unused: Vec<u32> = (0..=u32::MAX).rev().filter(|uid| !all.resolved.contains_key(uid)).take(team.weapon_states.len()).collect();
        for (uid, (n, (w, configured))) in unused.into_iter().zip(&team.weapon_states) {
            states.insert(*n, CopyState { uid, id: w.id.clone(), uncap: 0, skill_level: w.skill_level });
            all.resolved.insert(uid, w.clone());
            all.configured.extend(configured.clone().map(|c| (uid, c)));
        }
        all.judge_pieces(inv, team, &states)
    }

    /// Puts the team together again and finds the reserves its rank counts.
    fn seated<'a>(&'a self, inv: &'a Inventory, team: &'a Finished) -> Option<Seated<'a>> {
        let raid = self.facts.raids.get(team.raid)?;
        let (class, mc) = self.package(&team.job, raid)?;
        let picks = &team.build.selections;
        let front = self.front(inv, raid, team.build)?;
        let copies: BTreeMap<u32, &CopyState> = inv.weapons.iter().chain(&self.variants).map(|c| (c.uid, c)).collect();
        let grid: Vec<Piece> = team.weapons.iter().map(|uid| self.piece(copies.get(uid)?)).collect::<Option<_>>()?;
        let summons: Vec<&str> = picks.summons.iter().map(|s| s.id.as_str()).collect();
        let summary = Summary::new(front, mc);
        let fixed = Fixed {
            raid, class, front, summary, paired: self.paired(&front, mc, team.ca), ca: team.ca, plan: team.plan,
            strategy: Strategy::Mixed, rank: team.build.priority.clone().try_into().ok()?, totals: vec![],
        };
        // The search only names the reserves it asked for. Others fill the rest and don't count.
        let bench: Vec<&str> = picks.characters[3..].iter().map(|s| s.id.as_str()).collect();
        let at = |n: usize| bench.get(n).copied().unwrap_or("");
        let (strategy, gear) = [[at(0), at(1)], [at(0), ""], [at(1), ""], ["", ""]].into_iter().find_map(|reserve| {
            let gear = self.assembled(inv, raid, class, team.build, reserve, front.map(|p| p.id), grid.clone())?;
            let (strategy, rank) = self.ranked(&fixed, &gear)?;
            (rank == fixed.rank).then_some((strategy, gear))
        })?;
        let fixed = Fixed { strategy, totals: self.totals(raid, class, &gear, &self.team(class, &front)), ..fixed };
        Some(Seated { fixed, gear, grid, summons, copies, bench, mc })
    }

    /// How a finished team was evaluated. Searching leaves that out, because only one team is shown.
    pub(super) fn explain_build(&self, inv: &Inventory, raid_id: &str, ca: bool, plan: Plan, build: &Build) -> Option<evaluation::Evaluation> {
        let raid = self.facts.raids.get(raid_id)?;
        let job = Job { id: build.class_id.clone(), skills: build.skills.clone() };
        let (class, mc) = self.package(&job, raid)?;
        let ranked = &build.ranked;
        let mut front = self.front(inv, raid, build)?;
        let rank: Priority = build.priority.clone().try_into().ok()?;
        let copies: BTreeMap<u32, &CopyState> = inv.weapons.iter().chain(&self.variants).map(|c| (c.uid, c)).collect();
        let grid: Vec<Piece> = ranked.weapons.iter().map(|uid| self.piece(copies.get(uid)?)).collect::<Option<_>>()?;
        let mut gear = self.assembled(inv, raid, class, build, ranked.asked.each_ref().map(String::as_str), front.map(|p| p.id), grid)?;
        gear.hand_and_subs.retain(|(_, w)| !w.id.is_empty());
        if self.facts.interactions { interactions::bind(&mut front); }
        let strategy = [Strategy::Charge, Strategy::Normal, Strategy::Mixed].into_iter().find(|s| s.name() == build.strategy)?;
        let bench: Vec<&str> = build.selections.characters[3..].iter().map(|s| s.id.as_str()).collect();
        // An open place stays where the search left it.
        let mut fills = bench.iter().copied().filter(|id| !ranked.asked.iter().any(|a| a == id));
        let reserve = ranked.asked.each_ref().map(|id| if id.is_empty() { fills.next().unwrap_or("") } else { id.as_str() });
        Some(self.explain(&evaluation::Chosen {
            raid, job: &job, class, mc, front, reserve, gear: &gear, ca, plan, strategy, rank, notices: ranked.notices.clone(),
        }))
    }

    fn front<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, build: &Build) -> Option<[Pick<'a>; 3]> {
        let pick = |n: usize| {
            let (id, stage) = inv.front.get_key_value(&build.selections.characters.get(n)?.id)?;
            let actor = self.actor(id, *stage)?;
            Some(Pick { id: id.as_str(), actor, tools: raid.tools(actor.skills.iter()) })
        };
        Some([pick(0)?, pick(1)?, pick(2)?])
    }

    /// The equipment of a finished team, as these characters use it.
    #[allow(clippy::too_many_arguments)]
    fn assembled<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, class: &Class, build: &'a Build, reserve: [&'a str; 2], front: [&'a str; 3], grid: Vec<Piece<'a>>) -> Option<Gear<'a>> {
        let summons: Vec<&str> = build.selections.summons.iter().map(|s| s.id.as_str()).collect();
        let starting_bar = reserve.iter().filter_map(|id| self.facts.actors.get(*id)).flat_map(|a| &a.skills).map(|s| s.starting_bar).max().unwrap_or(0);
        let gear = Gear {
            hand_and_subs: vec![], summons: summons.clone(), reserve, reserve_names: [""; 2], grid: Default::default(), ca_weapon: false,
            no_bar: false, family_count: 0, starting_bar, passives: [0; 2], front: if self.personal { front } else { [""; 3] }, sub_cap: 0., sub_hp: 0., advantage: 0., sub_boosts: [0.; 2],
            amplified: self.personal, dominion: None,
        };
        self.with_summons(inv, raid, class, &gear, summons, grid)
    }

    /// The team with every other owned character in one front place, and how many are kept out because
    /// another version is in the team. Nobody is in a team twice, in whatever version.
    fn others<'a>(&'a self, inv: &'a Inventory, seated: &Seated<'a>, slot: usize) -> (Vec<Fixed<'a>>, usize) {
        let (f, bench) = (&seated.fixed, &seated.bench);
        let taken: BTreeSet<&str> = (0..3).filter(|n| *n != slot).map(|n| f.front[n].actor.name.as_str())
            .chain(bench.iter().filter_map(|id| self.facts.actors.get(*id)).map(|a| a.name.as_str())).collect();
        let (mut found, mut kept_out) = (Vec::new(), 0);
        for (id, stage) in inv.front.iter().filter(|(id, _)| f.front.iter().all(|p| p.id != *id) && !bench.contains(&id.as_str())) {
            let Some(actor) = self.actor(id, *stage) else { continue };
            if taken.contains(actor.name.as_str()) { kept_out += 1; continue; }
            let mut front = f.front;
            front[slot] = Pick { id: id.as_str(), actor, tools: Tools::read(actor.skills.iter(), f.raid.foe) };
            found.push(Fixed { front, summary: Summary::new(front, seated.mc), paired: self.paired(&front, seated.mc, f.ca), ..f.clone() });
        }
        (found, kept_out)
    }

    /// The equipment as it is worth with this front row, whose passives can differ.
    fn with_their_passives<'a>(&'a self, inv: &'a Inventory, seated: &Seated<'a>, f: &Fixed<'a>) -> Option<Gear<'a>> {
        let gear = &seated.gear;
        let passive = |id: &str| self.facts.actors.get(id).is_some_and(|a| a.skills.iter().any(|s| s.family_passive > 0));
        if !self.personal || !gear.front.iter().copied().chain(f.front.map(|p| p.id)).any(passive) { return Some(gear.clone()); }
        self.with_weapons(inv, f.raid, f.class, &Gear { front: f.front.map(|p| p.id), ..gear.clone() }, seated.grid.clone())
    }

    /// How each of these front rows ranks with the team's equipment. Most have no passive that changes it.
    fn orders<'a>(&'a self, inv: &'a Inventory, seated: &Seated<'a>, teams: &[Fixed<'a>]) -> Vec<Option<Order>> {
        let weapons: Vec<_> = seated.grid.iter().map(|x| x.1).collect();
        let mut known: Vec<([u16; 2], Option<Gear>)> = vec![(seated.gear.passives, Some(seated.gear.clone()))];
        teams.iter().map(|f| {
            let ids = f.front.map(|p| p.id);
            let added = if self.personal { self.passives(seated.gear.reserve.into_iter().chain(ids), &weapons) } else { seated.gear.passives };
            let at = known.iter().position(|k| k.0 == added).unwrap_or_else(|| {
                known.push((added, self.with_their_passives(inv, seated, f)));
                known.len() - 1
            });
            self.order(f, known[at].1.as_ref()?)
        }).collect()
    }

    /// The front row after the best single change of a character, if one ranks higher with the same plan.
    pub(super) fn better_front(&self, inv: &Inventory, team: &Finished) -> Option<[String; 3]> {
        let seated = self.seated(inv, team)?;
        let now = (true, seated.fixed.rank);
        (0..3).flat_map(|slot| {
            let found = self.others(inv, &seated, slot).0;
            let orders = self.orders(inv, &seated, &found);
            found.into_iter().zip(orders).filter_map(|(f, order)| Some((order.filter(|o| *o > now)?, Reverse(f.front.map(|p| p.id.to_string()))))).collect::<Vec<_>>()
        })
            .max().map(|(_, front)| front.0)
    }

    fn judge_pieces<'a>(&'a self, inv: &'a Inventory, finished: &'a Finished, states: &'a BTreeMap<usize, CopyState>)
        -> Option<TeamWorth>
    {
        let seated = self.seated(inv, finished)?;
        let Seated { fixed, gear, grid, summons, copies, .. } = &seated;
        let (raid, class) = (fixed.raid, fixed.class);
        let judged = |gear: Option<&Gear>| self.compare(fixed, fixed, gear);

        let support = self.borrowed.as_ref().or_else(|| self.summons.get(&inv.support))?;
        let mut grids = Grids::new(self, raid);
        let mut routes = Routes::new(&fixed.summary, fixed.paired, self.facts.interactions, fixed.ca, fixed.plan);
        let team = self.team(class, &fixed.front);
        let mut passives = grids.passives(gear.reserve.into_iter().chain(gear.front));
        let sat: Vec<Known> = grid.iter().map(|p| grids.know(*p)).collect();
        let sat: Vec<&Known> = sat.iter().collect();
        // Only the order of every option is worked out here. The few that are listed get their totals after that.
        let mut order = |grid: &[&Known<'a>], setting: &mut Setting| {
            let offer = grids.offer(grid, setting, &mut passives)?;
            grids.rank(grid, &offer, &mut routes, &team).map(|(strategy, rank)| (strategy == fixed.strategy, rank))
        };
        let reader = Grids::new(self, raid);
        let mut setting = reader.setting(&self.summons[summons[0]], self.summon_atk(summons), gear.sub_cap, gear.sub_hp, gear.advantage, gear.sub_boosts, gear.starting_bar, support);

        // Weapons. Copies in the same state are worth the same.
        let used: BTreeSet<u32> = grid.iter().map(|(c, _)| self.real(c.uid)).collect();
        let mut spare: BTreeMap<_, Known> = BTreeMap::new();
        let owned: BTreeSet<u32> = inv.weapons.iter().map(|w| w.uid).collect();
        for piece in copies.values().filter(|c| owned.contains(&self.real(c.uid)) && !used.contains(&self.real(c.uid))).filter_map(|c| self.piece(c)) {
            let (c, w) = piece;
            if w.id.is_empty() { continue; }
            spare.entry((&c.id, c.uncap, c.skill_level, w.atk.to_bits(), self.stated(piece).then_some(c.uid))).or_insert_with(|| reader.know(piece));
        }
        let with = |grid| self.with_weapons(inv, raid, class, gear, grid);
        let weapons = (0..grid.len()).map(|slot| {
            let mut best: BTreeMap<&str, (Option<Order>, u32, Piece)> = BTreeMap::new();
            let (mut out, mut rules) = (BTreeSet::new(), Vec::new());
            let rest = replaced(grid, slot, None);
            let mut now = sat.clone();
            for known in spare.values() {
                let piece = known.piece;
                let (c, w) = piece;
                if c.id == grid[slot].0.id || (slot == 0 && (!class.weapons.contains(&w.weapon_type) || self.sub_only.contains(&c.uid))) { continue; }
                if clashes(&rest, piece) {
                    out.insert(c.id.as_str());
                    for (rule, uid) in rest.iter().filter_map(|(c, other)| Some((exclusion(w, other)?, self.real(c.uid)))) {
                        if !rules.contains(&(rule, uid)) { rules.push((rule, uid)); }
                    }
                    continue;
                }
                now[slot] = known;
                let order = order(&now, &mut setting);
                let entry = best.entry(&c.id).or_insert((None, c.uid, piece));
                if order > entry.0 { *entry = (order, c.uid, piece); }
            }
            out.retain(|id| !best.contains_key(id));
            let (compared, alternatives) = top(best, |piece| judged(with(replaced(grid, slot, Some(*piece))).as_ref()));
            Worth {
                kept_out: (out.len(), rules),
                without: (slot > 0).then(|| judged(with(rest).as_ref())), alternatives, compared,
                other_state: states.get(&slot).map(|c| judged(self.piece(c).and_then(|p| with(replaced(grid, slot, Some(p)))).as_ref())),
            }
        }).collect();

        // Summons. The second place is the friend's.
        let other = |slot: usize, id: &str| {
            let mut other = summons.clone();
            other[slot] = self.summons.get_key_value(id)?.0.as_str();
            Some(other)
        };
        let with = |slot: usize, id: &str| self.with_summons(inv, raid, class, gear, other(slot, id)?, grid.clone());
        let summons = (0..summons.len()).filter(|slot| *slot != 1).map(|slot| {
            let mut best = BTreeMap::new();
            for id in self.summons.keys().filter(|id| !id.is_empty() && !id.ends_with(OTHER_STATE)) {
                let taken = summons.iter().enumerate().any(|(n, s)| n != 1 && s == id);
                if taken || (slot == 0 && !leads(&self.summons[id], self.element)) { continue; }
                let now = other(slot, id).expect("the summon was listed");
                let subs = now.iter().skip(2).copied();
                let [sub_cap, sub_hp, advantage] = self.strongest_subs(subs.clone());
                let mut setting = reader.setting(&self.summons[now[0]], self.summon_atk(&now), sub_cap, sub_hp, advantage, self.sub_boosts(subs), gear.starting_bar, support);
                best.insert(id.as_str(), (order(&sat, &mut setting), id.clone(), id));
            }
            let (compared, alternatives) = top(best, |id| judged(with(slot, id).as_ref()));
            let other = format!("{}{OTHER_STATE}", summons[slot]);
            (slot, Worth {
                kept_out: (0, vec![]),
                without: (slot > 0).then(|| judged(with(slot, NOTHING).as_ref())), alternatives, compared,
                other_state: finished.summon_states.contains_key(&slot).then(|| judged(with(slot, &other).as_ref())),
            })
        }).collect();

        let front = (0..3).map(|slot| {
            let (found, kept_out) = self.others(inv, &seated, slot);
            let orders = self.orders(inv, &seated, &found);
            let best = found.iter().zip(orders).map(|(now, order)| (now.front[slot].id, (order, now.front[slot].id.to_string(), now))).collect();
            let (compared, list) = top(best, |now| self.compare(fixed, now, self.with_their_passives(inv, &seated, now).as_ref()));
            let best = list.into_iter().filter_map(|(id, judged)| {
                let actor = self.actor(inv.front.get_key_value(&id)?.0, inv.front[&id])?;
                let tools = tool_change(&fixed.front[slot].tools, &raid.tools(actor.skills.iter()));
                Some(Member { id, judged, tools })
            }).collect();
            Others { best, compared, kept_out }
        }).collect();
        Some(TeamWorth { weapons, summons, front })
    }

    /// The same setup with these summons.
    pub(super) fn with_summons<'a>(&'a self, inv: &'a Inventory, raid: &Encounter, class: &Class, gear: &Gear<'a>, summons: Vec<&'a str>, grid: Vec<Piece<'a>>) -> Option<Gear<'a>> {
        let subs = summons.iter().skip(2).copied();
        let [sub_cap, sub_hp, advantage] = self.strongest_subs(subs.clone());
        let sub_boosts = self.sub_boosts(subs);
        self.with_weapons(inv, raid, class, &Gear { summons, sub_cap, sub_hp, advantage, sub_boosts, ..gear.clone() }, grid)
    }

    fn ranked(&self, f: &Fixed, gear: &Gear) -> Option<(Strategy, Priority)> {
        self.rank(f.raid, f.class, &f.front, &f.summary, f.paired, gear, f.ca, f.plan)
    }

    /// Teams with the chosen plan come before others, whose ATK can't be compared.
    fn order(&self, f: &Fixed, gear: &Gear) -> Option<Order> {
        self.ranked(f, gear).map(|(strategy, rank)| (strategy == f.strategy, rank))
    }

    /// `now` has the characters after the change.
    fn compare(&self, f: &Fixed, now: &Fixed, gear: Option<&Gear>) -> Judged {
        let Some((gear, (strategy, rank))) = gear.and_then(|g| Some((g, self.ranked(now, g)?))) else { return Judged { result: Verdict::NoTeam, strategy: None, change: None } };
        let same = strategy == f.strategy;
        let (attack, hp) = (tenth(100. * (rank[9] as f64 / f.rank[9] as f64 - 1.)), tenth((rank[10] - f.rank[10]) as f64 / 100.));
        let first = (0..rank.len()).find(|n| same && rank[*n] != f.rank[*n]).map(Criterion::of);
        let decided_by = first.filter(|c| match c { Criterion::Attack => attack != 0., Criterion::Hp => hp != 0., _ => true });
        let differs = (0..rank.len()).filter(|n| same && rank[*n] != f.rank[*n]).map(|n| Differs { what: Criterion::of(n), better: rank[n] > f.rank[n] })
            .filter(|d| !matches!(d.what, Criterion::Attack | Criterion::Hp)).collect();
        let result = match decided_by {
            _ if !same => Verdict::OtherStrategy,
            None => Verdict::Same,
            Some(_) if rank < f.rank => Verdict::Weaker,
            Some(_) => Verdict::Stronger,
        };
        let now = self.totals(f.raid, f.class, gear, &self.team(f.class, &now.front));
        let of = |list: &[(Domain, f64)], d: Domain| list.iter().find(|t| t.0 == d).map_or(0., |t| t.1);
        let domains = f.totals.iter().map(|t| t.0).chain(now.iter().map(|t| t.0).filter(|d| !f.totals.iter().any(|t| t.0 == *d)));
        let totals = domains.map(|domain| Moved { domain, unit: super::evaluation::unit(domain), from: of(&f.totals, domain), to: of(&now, domain) }).filter(|m| m.from != m.to).collect();
        Judged { result, strategy: (!same).then(|| strategy.name()), change: Some(Change { attack: same.then_some(attack), hp, decided_by, differs, totals }) }
    }
}

type Order = (bool, Priority);

fn tool_change(old: &Tools, new: &Tools) -> ToolChange {
    let more = |a: &Tools, b: &Tools| -> Vec<Domain> {
        let pairs = super::evaluation::tools(a).into_iter().zip(super::evaluation::tools(b));
        let mut list: Vec<_> = pairs.filter(|(a, b)| a.found && (!b.found || a.amount > b.amount)).map(|(a, _)| a.domain).collect();
        if a.debuffs & !b.debuffs != 0 { list.push(Domain::Debuffs); }
        if a.protect && !b.protect { list.push(Domain::Protection); }
        list
    };
    ToolChange { gains: more(new, old), loses: more(old, new) }
}

/// The grid with another weapon in one place, or none.
fn replaced<'a>(grid: &[Piece<'a>], slot: usize, piece: Option<Piece<'a>>) -> Vec<Piece<'a>> {
    grid.iter().enumerate().filter_map(|(n, p)| if n == slot { piece } else { Some(*p) }).collect()
}

/// What a change is given in, so that a difference never reads as zero.
pub(super) fn tenth(value: f64) -> f64 { (value * 10.).round() / 10. + 0. }

pub(super) fn round(value: f64) -> f64 { (value * 100.).round() / 100. + 0. }

/// How many could go there, and the best of those that leave a team.
fn top<Id: Clone, G>(best: BTreeMap<&str, (Option<Order>, Id, G)>, judged: impl Fn(&G) -> Judged) -> (usize, Vec<(Id, Judged)>) {
    let compared = best.len();
    let mut list: Vec<_> = best.into_values().filter(|b| b.0.is_some()).collect();
    list.sort_by(|a, b| b.0.cmp(&a.0));
    list.truncate(LISTED);
    (compared, list.into_iter().map(|(_, id, option)| (id, judged(&option))).collect())
}
