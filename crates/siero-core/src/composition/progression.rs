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
            let [effect] = item.bonuses.as_mut_slice() else {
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

#[derive(Deserialize)]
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

    pub(super) fn dominion(&self) -> Option<(f64, f64)> {
        Some((*self.effects.get("sabre_atk")?, *self.effects.get("sabre_hp")?))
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
            self.sabre = sabre_characters(db).map_err(|e| e.to_string())?;
        }
        self.configured = configs;
        Ok(())
    }

    /// Who gets a bonus for sabre users: the MC, and places in the front line.
    pub(super) fn sabre_users(&self, class: &Class, front: &[Pick; 3]) -> (bool, Vec<usize>) {
        (class.weapons.iter().any(|s| s == "sabre"), (0..3).filter(|i| self.sabre.contains(front[*i].id)).collect())
    }

    pub(super) fn recipients(&self, class: &Class, front: &[Pick; 3]) -> usize {
        usize::from(class.weapons.iter().any(|s| s == "sabre"))
            + front.iter().filter(|p| self.sabre.contains(p.id)).count()
    }

    pub(super) fn explain_configured(&self, gear: &Gear, class: &Class, front: &[Pick; 3],
                                    details: &mut Vec<Stat>, decisions: &mut Vec<Evidence>) {
        for (copy, w) in &gear.hand_and_subs {
            let Some(c) = self.configured.get(&copy.uid) else { continue };
            let label = format!("{} #{} SL{}", w.name, copy.uid, copy.skill_level);
            decisions.push(Evidence::Equipment { message: format!("{label}: {}", c.names.join(", ")) });
            // The rest has no row of its own yet. The evidence lists it.
            for (stat, value) in c.effects.iter().filter(|(stat, _)| !self.personal || matches!(stat.as_str(), "sabre_atk" | "sabre_hp" | "chain_cap")) {
                let condition = if stat.starts_with("sabre_") {
                    let (mc, places) = self.sabre_users(class, front);
                    let names: Vec<_> = mc.then_some("MC").into_iter().chain(places.into_iter().map(|i| front[i].actor.name.as_str())).collect();
                    if names.is_empty() { continue; }
                    format!("Sabre specialty only ({}). Separate from grid-wide totals.", names.join(", "))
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

/// Everyone with the sabre specialty.
pub(super) fn sabre_characters(db: &Connection) -> rusqlite::Result<BTreeSet<String>> {
    db.prepare("SELECT id FROM characters WHERE instr(',' || lower(specialty) || ',', ',sabre,') > 0")?
        .query_map([], |r| r.get(0))?.collect()
}

impl Gear<'_> {
    pub(super) fn adjust(&self, raw: i64, mut health: i64, recipients: usize) -> (i64, i64) {
        // Average only the ranking proxy. Never report an averaged buff on individual actors.
        let mut factor = 1. + self.advantage / 100.;
        if let Some((atk, hp)) = self.dominion {
            let share = recipients as f64 / 4.;
            factor *= 1. + share * atk / (100. + self.grid.ex);
            health += (share * hp * 100.).round() as i64;
        }
        ((raw as f64 * factor).round() as i64, health)
    }
}
