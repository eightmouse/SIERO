//! One-shot input compiled from pinned source evidence by the offline resolver.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmed {
    inventory: Inventory,
    raid: String,
    ca: bool,
    copies: BTreeMap<u32, Attack>,
    stones: BTreeMap<String, Stone>,
    limits: Vec<String>,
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
    pub fn build_confirmed(mut self, request: Confirmed) -> Result<Build> {
        let inv = &request.inventory;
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
        let mut result = self.build(inv, &request.raid, request.ca, Search::Bounded)?;
        result.limits.extend(request.limits);
        Ok(result)
    }
}
