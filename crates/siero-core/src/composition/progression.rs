//! One-shot input compiled from pinned source evidence by the offline resolver.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmed {
    inventory: Inventory,
    pub(super) raid: String,
    pub(super) ca: bool,
    copies: BTreeMap<u32, Attack>,
    stones: BTreeMap<String, Stone>,
    limits: Vec<String>,
    #[serde(default)]
    configured: BTreeMap<u32, Configured>,
    #[serde(default)]
    profiles: BTreeMap<String, Profile>,
    borrowed: Option<Profile>,
}

#[derive(Deserialize)]
struct Attack {
    atk: u32,
    percent: f64,
    maximum_percent: f64,
}

#[derive(Deserialize)]
struct Stone {
    stage: u32,
    atk: u32,
    elemental: Option<u32>,
}

impl Catalog {
    // Consume the scoped catalog so a UID or stage cannot leak into another build.
    pub fn build_confirmed(self, db: &Connection, request: Confirmed) -> Result<Build> {
        self.prepare_confirmed(db, request)?()
    }

    pub fn prepare_confirmed(self, db: &Connection, request: Confirmed) -> Result<impl Fn() -> Result<Build>> {
        self.prepare_for(db, request, Plan::Auto, Search::Bounded)
    }

    pub fn prepare_for(mut self, db: &Connection, request: Confirmed, plan: Plan, search: Search)
        -> Result<impl Fn() -> Result<Build>>
    {
        if (plan == Plan::Normal && request.ca) || (plan == Plan::Charge && !request.ca) {
            return Err("Strategy conflicts with confirmed CA state".into());
        }
        let inv = &request.inventory;
        if let Some(profile) = request.borrowed {
            self.borrowed = Some(self.profile(&inv.support, profile)?);
            for (id, state) in request.profiles {
                let stone = self.profile(&id, state)?;
                self.summons.insert(id, stone);
            }
            self.configure(db, inv, request.configured)?;
        } else if !request.configured.is_empty() || !request.profiles.is_empty() {
            return Err("Missing borrowed profile".into());
        }
        for copy in &inv.weapons {
            let Some(value) = request.copies.get(&copy.uid) else {
                continue;
            };
            let (stage, base) = self.weapons.get(&copy.id).ok_or("Unsupported weapon family or skills")?;
            // Retain the catalog's group, conditions and family rules. Only an
            // exact point on a single ordinary ATK curve is supported here.
            let mut item = base.clone();
            let Some(effect) = engine::only_gain(&mut item.bonuses) else {
                return Err("Unsupported progression curve".into());
            };
            if copy.uncap > *stage || copy.skill_level == 0
                || copy.skill_level > engine::skill_level_for_uncap(copy.uncap)
                || value.atk == 0 || value.atk as f64 > base.atk
                || effect.stat != "atk" || effect.formula.is_some()
                || effect.value != value.maximum_percent || !(0.0..=effect.value).contains(&value.percent)
            {
                return Err("Unverified weapon state".into());
            }
            effect.value = value.percent;
            item.fixed = item.bonuses.clone();
            item.atk = value.atk as f64;
            item.skill_level = copy.skill_level;
            self.resolved.insert(copy.uid, item);
        }
        for (id, state) in request.stones {
            let stone = self.summons.get_mut(&id).ok_or("Unsupported summon")?;
            if state.stage > stone.stage || state.atk == 0 || state.atk as f64 > stone.atk {
                return Err("Unverified summon state".into());
            }
            if let Some(percent) = state.elemental {
                stone.main = vec![bonus("atk", "elemental", percent as f64)];
            }
            stone.atk = state.atk as f64;
            stone.stage = state.stage;
        }
        Ok(move || {
            let mut result = self.build_for(&request.inventory, &request.raid, request.ca, search, plan)?;
            let mut limits = Caveats::default();
            for text in &request.limits { limits.push(N::StatedWithInput, text.as_str()); }
            result.add_limits(limits);
            Ok(result)
        })
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct Configured {
    atk: u32,
    names: Vec<String>,
    pub(super) effects: BTreeMap<String, f64>,
    /// The skill behind each effect, where the input names it.
    #[serde(skip)]
    pub(super) skills: BTreeMap<String, String>,
}

/// Selected options that join the grid. The others have their own recipients or no rule.
pub(super) const GRID_STATS: [&str; 5] = ["atk", "hp", "double_attack_rate", "triple_attack_rate", "critical_rate"];

impl Configured {
    /// Skills the player stated, as (skill, stat, percent). ATK comes with the copy itself.
    pub(super) fn stated(names: Vec<String>, effects: Vec<(String, String, f64)>) -> Self {
        let skills = effects.iter().map(|(skill, stat, _)| (stat.clone(), skill.clone())).collect();
        let count = effects.len();
        let effects: BTreeMap<_, _> = effects.into_iter().map(|(_, stat, value)| (stat, value)).collect();
        assert_eq!(count, effects.len(), "two skills with the same effect");
        Self { atk: 0, names, effects, skills }
    }

    /// The weapon type whose users get the first skill, and its ATK and HP.
    pub(super) fn dominion(&self) -> Option<(&str, f64, f64)> {
        let (users, atk) = self.effects.iter().find_map(|(stat, v)| Some((stat.strip_suffix("_atk")?, *v)))?;
        Some((users, atk, *self.effects.get(&format!("{users}_hp"))?))
    }

    /// Whether this is the ATK or HP that only users of the weapon type get.
    pub(super) fn for_users(&self, stat: &str) -> bool {
        self.dominion().is_some_and(|(users, ..)| stat.strip_prefix(users).is_some_and(|s| s.starts_with('_')))
    }
}

#[derive(Deserialize)]
struct Profile {
    role: String,
    stage: u32,
    atk: u32,
    effects: Aura,
}

#[derive(Deserialize)]
struct Aura {
    elemental: Option<f64>,
    omega: Option<f64>,
    family: Option<String>,
    hp: Option<f64>,
    advantage: Option<f64>,
    required_count: Option<u32>,
}

impl Catalog {
    pub(super) fn slot(&self, id: &str, index: usize) -> &Summon {
        if index == 1 {
            if let Some(friend) = &self.borrowed { return friend; }
        }
        &self.summons[id]
    }

    fn profile(&self, id: &str, p: Profile) -> Result<Summon> {
        let original = self.summons.get(id).ok_or("Unsupported summon catalog entry")?;
        let mut s = Summon {
            name: original.name.clone(), stage: p.stage, atk: p.atk as f64,
            main: vec![], sub: vec![],
        };
        let a = p.effects;
        if matches!(p.role.as_str(), "main" | "support") {
            if let Some(v) = a.elemental {
                let mut b = bonus("atk", "elemental", v);
                b.condition = a.required_count.map(|n| format!("{n} matching summons in main and stat slots"));
                s.main.push(b);
            }
            if let Some(v) = a.hp { s.main.push(bonus("hp", "normal", v)); }
            if let Some(v) = a.omega {
                if a.family.as_deref() != engine::omega_family(self.element) {
                    return Err("Incompatible Omega aura family".into());
                }
                s.main.push(bonus("aura_boost", "omega", v));
            }
        } else {
            if let Some(v) = a.hp { s.sub.push(bonus("hp", "normal", v)); }
            if let Some(v) = a.advantage {
                let mut b = bonus("advantage", "other", v);
                b.condition = Some("advantage".into());
                s.sub.push(b);
            }
        }
        Ok(s)
    }

    fn configure(&mut self, db: &Connection, inv: &Inventory, configs: BTreeMap<u32, Configured>) -> Result<()> {
        if configs.is_empty() { return Ok(()); }
        let locked_keys = inv.locked_subs.iter().filter(|uid| {
            configs.get(uid).and_then(Configured::dominion).is_some()
        }).count();
        if locked_keys > 1 {
            return Err("Conflicting locked Ultima configurations".into());
        }
        let weapons: BTreeMap<_, _> = engine::load_weapons(db, self.element)
            .map_err(|e| e.to_string())?.into_iter().map(|w| (w.id.clone(), w)).collect();
        for copy in &inv.weapons {
            let Some(c) = configs.get(&copy.uid) else { continue };
            let w = weapons.get(&copy.id).ok_or("Missing configured equipment")?;
            if !matches!(w.series.as_deref(), Some("grand" | "ultima")) ||
                c.atk == 0 || copy.skill_level > engine::skill_level_for_uncap(copy.uncap) {
                return Err("Unverified configured copy".into());
            }
            let mut item = w.clone();
            // Replace the legacy load entirely. Never inherit the max-level or default key bonuses.
            item.atk = c.atk as f64;
            item.skill_level = copy.skill_level;
            item.key_slots.clear();
            item.chosen.clear();
            item.families.clear();
            item.unread_skills = 0;
            item.base_unread = 0;
            item.bonuses = c.effects.iter().filter(|(stat, _)| GRID_STATS.contains(&stat.as_str())).map(|(stat, value)| bonus(stat, "normal", *value)).collect();
            item.fixed = item.bonuses.clone();
            self.resolved.insert(copy.uid, item);
        }
        if configs.values().any(|c| c.dominion().is_some()) {
            self.specialties = specialties(db).map_err(|e| e.to_string())?;
        }
        self.configured = configs;
        Ok(())
    }

    /// Who gets a bonus for users of a weapon type: the MC, and places in the front line.
    pub(super) fn users(&self, weapon_type: &str, class: &Class, front: &[Pick; 3]) -> (bool, Vec<usize>) {
        (self.mc(class).uses(weapon_type), (0..3).filter(|i| self.who(front[*i].id).uses(weapon_type)).collect())
    }

    pub(super) fn who(&self, id: &str) -> Who<'_> {
        Who { races: self.races.get(id).map_or(&[], Vec::as_slice), types: self.specialties.get(id).map_or(&[], Vec::as_slice) }
    }

    pub(super) fn mc<'a>(&self, class: &'a Class) -> Who<'a> {
        static RACES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(crate::party::mc_races);
        Who { races: &RACES, types: &class.weapons }
    }

    /// The MC and the front line.
    pub(super) fn team<'a>(&'a self, class: &'a Class, front: &[Pick; 3]) -> [Who<'a>; 4] {
        [self.mc(class), self.who(front[0].id), self.who(front[1].id), self.who(front[2].id)]
    }

    /// A row for each weapon whose boost to ATK reaches only some races or one specialty. No total has it.
    pub(super) fn explain_limited(&self, gear: &Gear, class: &Class, front: &[Pick; 3], details: &mut Vec<Stat>) {
        let team = self.team(class, front);
        let mut rows: Vec<Stat> = Vec::new();
        for b in &gear.grid.limited {
            let names: Vec<_> = team.iter().enumerate().filter(|(_, who)| b.reaches(who.types, who.races))
                .map(|(n, _)| if n == 0 { "MC" } else { front[n - 1].actor.name.as_str() }).collect();
            if names.is_empty() { continue; }
            let label = b.race_label(&gear.hand_and_subs[b.weapon].1.name);
            // Copies add up like any other skills of one total.
            if let Some(row) = rows.iter_mut().find(|r| r.label == label) { row.value = row.value.map(|v| v + b.value); continue; }
            rows.push(Stat { group: "Weapon skills", label, value: Some(b.value), unit: "%",
                condition: Some(format!("{} only ({}). Separate from grid-wide totals.", if b.races.is_empty() { type_names(&b.types) } else { race_names(&b.races) }, names.join(", "))) });
        }
        details.append(&mut rows);
    }

    pub(super) fn explain_configured(&self, gear: &Gear, class: &Class, front: &[Pick; 3],
                                    details: &mut Vec<Stat>, decisions: &mut Vec<Evidence>) {
        for (copy, w) in &gear.hand_and_subs {
            let Some(c) = self.configured.get(&copy.uid) else { continue };
            let label = format!("{} #{} SL{}", w.name, copy.uid, copy.skill_level);
            decisions.push(Evidence::Equipment { message: format!("{label}: {}", c.names.join(", ")) });
            // The rest has no row of its own yet. The evidence lists it.
            for (stat, value) in c.effects.iter().filter(|(stat, _)| !self.personal || c.for_users(stat) || *stat == "chain_cap") {
                let condition = if let Some((users, ..)) = c.dominion().filter(|_| c.for_users(stat)) {
                    let (mc, places) = self.users(users, class, front);
                    let names: Vec<_> = mc.then_some("MC").into_iter().chain(places.into_iter().map(|i| front[i].actor.name.as_str())).collect();
                    if names.is_empty() { continue; }
                    format!("{} only ({}). Separate from grid-wide totals.", type_names(&[users.to_string()]), names.join(", "))
                } else if stat == "chain_cap" {
                    "Chain burst cap only. No damage forecast.".into()
                } else {
                    "Before aura boosts. Already included in the grid.".into()
                };
                details.push(Stat { group: "Weapon skills", label: format!("{label} · {}", stat.replace('_', " ")),
                    value: Some(*value), unit: "%", condition: Some(condition) });
            }
        }
    }
}

/// "Primal characters and MC", from the races of a condition.
fn race_names(races: &[String]) -> String {
    let capital = |r: &String| r[..1].to_uppercase() + &r[1..];
    let named: Vec<_> = races.iter().filter(|r| *r != crate::skill_text::MAIN_CHARACTER).map(capital).collect();
    let characters = format!("{} characters", named.join(", "));
    if named.len() < races.len() { format!("{characters} and MC") } else { characters }
}

/// "Dagger specialty", in the form of a stated sword's row.
fn type_names(types: &[String]) -> String {
    format!("{} specialty", types.iter().map(|t| t[..1].to_uppercase() + &t[1..]).collect::<Vec<_>>().join(", "))
}

/// Names the chosen weapons that count without the drawback of their copy.
pub(super) fn unknown_drawbacks(gear: &Gear, limits: &mut Caveats) {
    let found = |w: &GridWeapon| super::worth::drawbacks(w).contains(&super::worth::Drawback::CopyDrawbackNotStated);
    let list: Vec<_> = gear.hand_and_subs.iter().enumerate().filter(|(_, (_, w))| found(w)).map(|(n, (_, w))| (n, w.name.as_str())).collect();
    if list.is_empty() { return; }
    let subjects: Vec<_> = list.iter().map(|(n, _)| (evaluation::SourceKind::Weapon, *n)).collect();
    let names: BTreeSet<_> = list.iter().map(|(_, name)| *name).collect();
    limits.about(N::CopyDrawbackNotStated, &subjects, None,
        format!("These weapons have a drawback that differs from copy to copy. SIERO doesn't know yours, so it isn't counted: {}.", names.into_iter().collect::<Vec<_>>().join(", ")));
}

/// Names the chosen weapons with a skill whose downside no rule evaluates.
pub(super) fn unevaluated_costs(gear: &Gear, limits: &mut Caveats) {
    let (mut subjects, mut names) = (Vec::new(), Vec::new());
    for (n, (_, w)) in gear.hand_and_subs.iter().enumerate() {
        let costs: BTreeSet<_> = w.bonuses.iter().filter(|b| engine::placed(b, n) == Some(engine::Off::Cost))
            .filter_map(|b| b.condition.as_deref()?.split(';').find_map(|p| p.strip_prefix("cost:"))).collect();
        if costs.is_empty() { continue; }
        // Copies of one weapon have the same downside. The interface names each subject.
        let text = format!("{} ({})", w.name, costs.into_iter().collect::<Vec<_>>().join(". "));
        if names.contains(&text) { continue; }
        subjects.push((evaluation::SourceKind::Weapon, n));
        names.push(text);
    }
    if subjects.is_empty() { return; }
    limits.about(N::WeaponCostNotEvaluated, &subjects, None,
        format!("SIERO can't evaluate a downside of these weapons, so the skill that has it isn't counted: {}.", names.join(", ")));
}

impl Gear<'_> {
    /// Whether `adjust` changes anything.
    pub(super) fn adjusts(&self) -> bool { self.dominion.is_some() || self.advantage > 0. || !self.grid.limited.is_empty() }

    pub(super) fn adjust(&self, raw: i64, health: i64, team: &[Share; 4]) -> (i64, i64) { self.adjustment(team).apply(raw, health) }

    pub(super) fn adjustment(&self, team: &[Share; 4]) -> Adjustment {
        Adjustment::new(self.advantage, self.dominion, self.grid.ex, !self.grid.limited.is_empty(), team)
    }

    /// What the boosts for some members do for one of them.
    pub(super) fn share(&self, who: &Who) -> Share {
        let (users, atk, _) = self.dominion.unwrap_or_default();
        let (uses, limited) = (who.uses(users), &self.grid.limited);
        let gain = if limited.is_empty() { 1. } else {
            self.grid.gain(limited.iter().filter(|b| b.reaches(who.types, who.races)), if uses { atk } else { 0. })
        };
        Share { gain, uses }
    }
}

/// How much more ATK one member has than the grid's totals say, and whether the Atma or Ultima boost reaches them.
#[derive(Clone, Copy)]
pub(super) struct Share { pub gain: f64, pub uses: bool }

/// What boosts that reach only some of the team do to the ranked ATK and HP.
pub(super) struct Adjustment { pub factor: f64, health: i64 }

impl Adjustment {
    pub(super) fn new(advantage: f64, dominion: Option<(&str, f64, f64)>, ex: f64, limited: bool, team: &[Share; 4]) -> Self {
        // Average only the ranking proxy. Never report an averaged buff on individual actors.
        let mut factor = 1. + advantage / 100.;
        let (_, atk, hp) = dominion.unwrap_or_default();
        let share = team.iter().filter(|who| who.uses).count() as f64 / 4.;
        if limited { factor *= team.iter().map(|who| who.gain).sum::<f64>() / 4.; } else { factor *= 1. + share * atk / (100. + ex); }
        Self { factor, health: (share * hp * 100.).round() as i64 }
    }

    pub(super) fn apply(&self, raw: i64, health: i64) -> (i64, i64) { ((raw as f64 * self.factor).round() as i64, health + self.health) }
}
