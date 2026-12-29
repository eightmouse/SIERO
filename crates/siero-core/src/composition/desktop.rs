//! Desktop boundary for the wiki test account. The optimizer only sees Inventory.
use super::*;
use crate::proven::{sample_collection, Collection};
use std::cmp::Reverse;

// Desktop rollout only. A matching phrase alone does not qualify a new raid.
const PILOT: [&str; 7] = [
    "atum-impossible",
    "colossus-ira-omega-impossible",
    "tiamat-aura-omega-impossible",
    "leviathan-mare-omega-impossible",
    "yggdrasil-arbos-omega-impossible",
    "celeste-ater-omega-impossible",
    "luminiera-credo-omega-impossible",
];

/// Raids whose saved pages were read one by one and ask for no special action, with the mechanics that
/// matter and that nothing here evaluates.
const REVIEWED: [(&str, &[&str]); 12] = [
    ("tiamat-impossible", &["debuffs on all allies at 75% HP", "10-hit damage to all allies at 50% HP", "two more targets with charge attacks of their own"]),
    ("colossus-impossible", &["the Right Arm, a second target with a very strong hit on one ally", "50% less damage taken by the foe from 10% HP on"]),
    ("leviathan-impossible", &["Azure Halo, a second target that shields the foe", "guaranteed triple attacks from 80% HP on"]),
    ("yggdrasil-impossible", &["the Voynich Circle, a second target with debuffs on all allies", "random debuffs on all allies"]),
    ("luminiera-impossible", &["two more targets", "debuffs on the foe removed at 75% HP", "stronger attacks from 25% HP on"]),
    ("celeste-impossible", &["debuffs on all allies in each phase", "damage based on max HP"]),
    ("shiva-impossible", &["8,000 damage to all allies in the second phase", "damage based on current HP", "debuffs on the foe removed at 40% HP"]),
    ("europa-impossible", &["buff loss", "a 750% hit on one ally at 75% HP", "21-hit damage to random allies at 25% HP"]),
    ("godsworn-alexiel-impossible", &["damage based on max HP to one ally", "20-hit damage to random allies"]),
    ("grimnir-impossible", &["multi-hit damage to random allies", "damage based on max HP", "less double and triple attack rate for allies"]),
    ("metatron-impossible", &["damage based on current HP", "strong hits on one or two allies in the second phase"]),
    ("avatar-impossible", &["99,999,999 damage to all allies at 10% HP", "debuffs on the foe removed at 50% HP", "66-hit damage to random allies at 25% HP"]),
];

/// Marks the reviewed raids. If the catalog names a check for one, the review no longer fits and it stays out.
pub(super) fn review(raids: &mut BTreeMap<String, Encounter>) {
    for (id, risks) in REVIEWED {
        let Some(raid) = raids.get_mut(id) else { continue };
        let checks = raid.hits.is_some() || raid.debuffs.is_some() || raid.ca_damage.is_some() || raid.skill_reduction.is_some()
            || raid.family.is_some() || raid.window.is_some() || raid.unverified_window.is_some();
        if checks { continue; }
        raid.no_check = true;
        raid.unmodelled.extend(risks.iter().map(|r| r.to_string()));
    }
}

#[derive(Serialize)]
pub struct Recommendation {
    pub element: Element,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventory_label: Option<&'static str>,
    #[serde(flatten)]
    pub build: Build,
}

pub(super) fn profile(id: &str, raid: &Encounter) -> Option<(Element, String)> {
    if !PILOT.contains(&id) && !raid.no_check { return None; }
    let element = Element::PLAYABLE.into_iter().find(|&el| raid.supports(el))?;
    let advice = if raid.no_check {
        let guard = if raid.party_pressure { " Normal attacks can hit all allies, so bring healing or protection." } else { "" };
        format!("No special check. Build for damage and staying alive.{guard}")
    } else if let Some(window) = &raid.window {
        match window.focus {
            Focus::SkillDamage => "Look for multi-hit damage skills alongside CA or normal attacks.",
            Focus::Debuff => "Bring multiple debuffs alongside CA or normal attacks.",
            Focus::NormalOrSkill => "Favor normal attacks with multiattack support or multi-hit skills.",
            Focus::ChargeOrSkill => "Favor charge attacks or bring multiple damage skills.",
            Focus::Dispel => "Bring buff removal alongside CA or normal attacks.",
        }.to_string()
    } else if let Some(n) = raid.skill_reduction {
        format!("Favor CA or normal attacks. Skill damage falls by {n}% per level.")
    } else {
        format!("Bring multi-hit skills for the {}-hit check. Auto can also consider a mixed team.", raid.hits?)
    };
    Some((element, advice))
}

#[derive(Serialize)]
pub struct Profile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventory_label: Option<&'static str>,
    advice: String,
    plans: Vec<Plan>,
}

fn capabilities(id: &str, raid: &Encounter) -> Option<(Element, Profile)> {
    let (element, advice) = profile(id, raid)?;
    Some((element, Profile { inventory_label: None, advice, plans: vec![Plan::Auto, Plan::Charge, Plan::Normal] }))
}

pub fn profiles(game: &Connection, json: &str) -> Result<BTreeMap<String, Profile>> {
    Ok(Catalog::read_facts(game, json)?.raids.into_iter().filter_map(|(id, raid)| {
        capabilities(&id, &raid).map(|(_, info)| (id, info))
    }).collect())
}

pub fn recommend(game: &Connection, json: &str, raid: &str, plan: Plan) -> Result<Recommendation> {
    let facts = Catalog::read_facts(game, json)?;
    let (element, info) = facts.raids.get(raid).and_then(|r| capabilities(raid, r))
        .ok_or("This encounter has no supported profile yet. Check Proven teams for recorded setups.")?;
    if !info.plans.contains(&plan) {
        return Err("This strategy is unavailable for the selected encounter.".into());
    }
    let catalog = Catalog { explain: true, swaps: true, ..Catalog::from_facts(game, facts, element)? };
    let owned = sample_collection(game).map_err(|e| e.to_string())?;
    let inventory = sample(&catalog, &owned)?;
    let mut build = catalog.build_for(&inventory, raid, plan != Plan::Normal, Search::Bounded, plan)?;
    let mut limits = Caveats::default();
    limits.push(N::WikiTestInventory, "Wiki test inventory at pack levels. Two class packages, shortlisted reserves, fixed stat summons and a borrowed support aura.");
    build.add_limits(limits);
    complete(game, &mut build, element, true).map_err(|e| e.to_string())?;
    Ok(Recommendation { element, build, inventory_label: None })
}

pub const TEST_LABEL: &str = "P4 test inventory";

/// Only the pinned, desktop-supplied bundle is accepted here. The webview sends a raid and plan.
pub fn preview(game: &Connection, bundle: &[serde_json::Value], raid: &str, plan: Plan) -> Result<Recommendation> {
    let entry = bundle.iter().find(|entry| {
        entry["request"]["raid"] == raid && entry["request"]["ca"] == (plan != Plan::Normal)
    }).ok_or("No supported P4 test inventory for this encounter and strategy.")?;
    let facts = Catalog::read_facts(game, &entry["facts"].to_string())?;
    let (element, info) = facts.raids.get(raid).and_then(|r| capabilities(raid, r))
        .ok_or("Unsupported encounter")?;
    if !facts.interactions || !info.plans.contains(&plan) {
        return Err("Missing confirmed interactions or unsupported plan.".into());
    }
    let request: Confirmed = serde_json::from_value(entry["request"].clone()).map_err(|e| e.to_string())?;
    let catalog = Catalog { explain: true, ..Catalog::from_facts(game, facts, element)? };
    let mut build = catalog.prepare_for(game, request, plan, Search::Bounded)?()?;
    build.limits.insert(0, "P4 test inventory with fixture progression, locked weapons and borrowed support. Proven teams use the separate wiki sample.".into());
    if let Some(e) = &mut build.evaluation { e.notices.insert(0, evaluation::Notice::new(N::ConfirmedTestInventory, &[], None)); }
    complete(game, &mut build, element, false).map_err(|e| e.to_string())?;
    Ok(Recommendation { element, build, inventory_label: Some(TEST_LABEL) })
}

/// Adds what the pack lists for the selected pieces. The wiki sample counts aura numbers straight
/// from the pack, so those are compared with their text too.
fn complete(game: &Connection, build: &mut Build, element: Element, sample: bool) -> crate::Result<()> {
    let Some(evaluation) = &mut build.evaluation else { return Ok(()) };
    let picks = &build.selections;
    let ids: Vec<_> = picks.characters.iter().chain(&picks.weapons).map(|s| s.id.clone()).collect();
    if sample {
        for (slot, s) in picks.summons.iter().enumerate() {
            let (main, sub): (Option<String>, Option<String>) =
                game.query_row("SELECT aura,sub_aura FROM summons WHERE id=?1", [&s.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let (role, text) = if slot < 2 { ("main", main) } else { ("sub", sub) };
            evaluation.review_aura(slot, &aura::Aura::read(&text.unwrap_or_default(), engine::summon_auras(game, &s.id, role)?));
        }
    }
    evaluation.complete(&evaluation::Index::load(game, Some(&ids))?, element, &BTreeMap::new(), &BTreeMap::new());
    build.match_details();
    Ok(())
}

fn sample(c: &Catalog, have: &Collection) -> Result<Inventory> {
    let front: BTreeMap<_, _> = c.facts.actors.iter()
        .filter(|(id, a)| a.element == c.element && have.characters.contains(*id))
        .map(|(id, a)| (id.clone(), a.uncap)).collect();
    // Allow overlap between candidate pools. The builder excludes active names.
    let mut bench: Vec<_> = front.keys().collect();
    bench.sort_by_key(|id| {
        let skills = &c.facts.actors[*id].skills;
        (Reverse(skills.iter().map(|s| s.starting_bar + s.family_passive).max().unwrap_or(0)), skills.len())
    });
    let reserves = bench.into_iter().take(3).map(|id| (id.clone(), front[id])).collect();
    let mut weapons = Vec::new();
    for (id, &(uncap, ref w)) in &c.weapons {
        for _ in 0..have.weapons.get(id).copied().unwrap_or(0) {
            weapons.push(CopyState { id: id.clone(), uid: weapons.len() as u32 + 1, uncap, skill_level: w.skill_level });
        }
    }
    // Prefer a friend Omega boost. Rank owned main auras separately. A friend
    // need not be owned. The four stat slots use the highest available ATK.
    let aura = |list: &[Bonus], stat: &str| list.iter()
        .filter(|b| b.stat == stat && (stat != "aura_boost" || b.group == "omega")
            && engine::applies_to_element(b, c.element))
        .map(|b| b.value as i32).max().unwrap_or(0);
    let primary = |s: &Summon| (aura(&s.main, "aura_boost"), aura(&s.main, "atk"));
    let (support, friend) = c.summons.iter().filter(|(_, s)| primary(s) > (0, 0))
        .max_by_key(|(_, s)| primary(s)).ok_or("No verified friend aura for this element.")?;
    let summons: BTreeMap<_, _> = c.summons.iter().filter(|(id, _)| have.summons.contains(*id))
        .map(|(id, s)| (id.clone(), s.stage)).collect();
    let mut ids: Vec<_> = summons.keys().cloned().collect();
    ids.sort_by_key(|id| Reverse(primary(&c.summons[id])));
    if ids.len() < 7 || primary(&c.summons[&ids[0]]) == (0, 0) {
        return Err("Need a supported main and six eligible sub summons in the test inventory.".into());
    }
    let mains = vec![ids.remove(0)];
    ids.sort_by_key(|id| Reverse(c.summons[id].atk as i64));
    let mut fixed_subs: Vec<_> = ids.drain(..4).collect();
    ids.sort_by_key(|id| Reverse(aura(&c.summons[id].sub, "hp")));
    fixed_subs.push(ids.remove(0));
    ids.sort_by_key(|id| Reverse(aura(&c.summons[id].sub, "damage_cap")));
    let sub_options = ids.into_iter().take(2).collect();
    let jobs = [("100301_sw", ["Armor Break II", "Rage IV", "Dispel"]),
                ("150301_sw", ["Unpredictable", "Bleak Disorder", "Dispel"])]
        .into_iter().map(|(id, skills)| Job { id: id.into(), skills: skills.map(String::from).to_vec() }).collect();
    Ok(Inventory { front, reserves, weapons, locked_subs: vec![], jobs, summons,
        mains, fixed_subs, sub_options, support: support.clone(), support_stage: friend.stage })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_text_does_not_enable_an_unreviewed_raid() {
        let raid = serde_json::from_str(r#"{"digest":"test","foe":"fire","party_pressure":true,"hits":20}"#).unwrap();
        assert_eq!(profile(PILOT[0], &raid).unwrap().0, Element::Water);
        assert!(profile("other", &raid).is_none());
    }

    #[test]
    fn a_reviewed_raid_counts_without_a_check_and_only_while_it_has_none() {
        let mut raids: BTreeMap<String, Encounter> = serde_json::from_str(r#"{
            "avatar-impossible":{"digest":"a","foe":"dark","party_pressure":true},
            "shiva-impossible":{"digest":"b","foe":"fire","party_pressure":false,"hits":20},
            "tiamat-nightmare":{"digest":"c","foe":"wind","party_pressure":false}}"#).unwrap();
        review(&mut raids);
        let avatar = &raids["avatar-impossible"];
        assert_eq!(profile("avatar-impossible", avatar).unwrap().0, Element::Light);
        assert!(avatar.unmodelled.iter().any(|r| r.contains("99,999,999")));
        assert!(!avatar.supports(Element::Fire));
        assert!(profile("shiva-impossible", &raids["shiva-impossible"]).is_none());
        assert!(profile("tiamat-nightmare", &raids["tiamat-nightmare"]).is_none());
    }

    #[test]
    #[ignore = "requires the local wiki pack and matching facts"]
    fn desktop_sample_builds() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pipeline/out");
        let db = Connection::open_with_flags(dir.join("game.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let json: String = db.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0))
            .unwrap_or_else(|_| std::fs::read_to_string(dir.join("composition.json")).unwrap());
        let profiles = profiles(&db, &json).unwrap();
        assert_eq!(profiles.len(), PILOT.len() + REVIEWED.len());
        let mut have = sample_collection(&db).unwrap();
        for id in PILOT.into_iter().chain(REVIEWED.map(|r| r.0)) {
            assert!(profiles.contains_key(id));
            assert_eq!(profiles[id].plans.len(), 3);
            for &plan in &profiles[id].plans {
                let result = recommend(&db, &json, id, plan).unwrap();
                let b = &result.build;
                let s = &b.selections;
                assert_eq!(b.raid_id, id);
                assert_eq!((s.characters.len(), s.weapons.len(), s.summons.len()), (5, 10, 8));
                assert!(s.characters.iter().all(|p| have.characters.contains(&p.id)));
                assert!(s.summons.iter().enumerate().all(|(i, p)| i == 1 || have.summons.contains(&p.id)));
                assert!(s.weapons.iter().all(|p| s.weapons.iter().filter(|w| w.id == p.id).count() <= have.weapons[&p.id]));
                assert!(!b.reasons.is_empty() && !b.limits.is_empty());
                if plan != Plan::Auto {
                    assert_eq!(b.strategy, if plan == Plan::Charge { "Charge Attack" } else { "Normal Attack" });
                }
                let wire = serde_json::to_value(&result).unwrap();
                assert_eq!(wire["selections"]["characters"][0]["id"], s.characters[0].id);
                let rows = wire["details"].as_array().unwrap();
                assert!(rows.iter().any(|r| r["label"] == "Character HP" && r["value"].is_null()));
                assert!(rows.iter().any(|r| r["label"] == "Equipment ATK" && r["value"].as_f64().unwrap() > 0.));
                assert!(rows.iter().any(|r| r["group"] == "Summon auras"));
                assert!(rows.iter().any(|r| r["label"] == "Enmity (estimate)" && r["value"] == 0.0 && r["condition"].is_string()));
                let evidence = wire["evidence"].as_array().unwrap();
                // A raid without a check gives no reason of its own.
                assert!(evidence.iter().any(|e| e["kind"] == "encounter") || REVIEWED.iter().any(|r| r.0 == id));
                assert!(evidence.iter().any(|e| e["kind"] == "skill" && e["source"].is_string() && e["effects"].is_array()));
                for e in evidence.iter().filter(|e| e["kind"] == "summon") {
                    assert_eq!(e["id"], s.summons[e["slot"].as_u64().unwrap() as usize].id);
                }
            }
        }
        assert!(recommend(&db, &json, "unknown", Plan::Auto).is_err());
        have.summons.clear();
        let catalog = Catalog::load(&db, &json, Element::Water).unwrap();
        assert!(sample(&catalog, &have).is_err());
    }

    /// Grids that ranked higher than the sample teams while their search ended without swaps.
    #[test]
    fn sample_teams_are_no_worse_than_known_grids() {
        const CELESTE: [&str; 9] = ["1040310100", "1040310100", "1040913600", "1040913600", "1040913600", "1040508800", "1040508800",
            "1040516900", "1040916200"];
        const LEVIATHAN: [&str; 9] = ["1040503400", "1040503400", "1040503400", "1040513600", "1040513600", "1040513600", "1040514600",
            "1040219700", "1040020600"];
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pipeline/out");
        let db = Connection::open_with_flags(dir.join("game.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let json: String = db.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0)).unwrap();
        let have = sample_collection(&db).unwrap();
        for (raid, plan, subs) in [
            ("celeste-ater-omega-impossible", Plan::Auto, CELESTE),
            ("celeste-ater-omega-impossible", Plan::Charge, CELESTE),
            ("celeste-ater-omega-impossible", Plan::Normal, CELESTE),
            ("leviathan-mare-omega-impossible", Plan::Normal, LEVIATHAN),
        ] {
            let result = recommend(&db, &json, raid, plan).unwrap();
            let catalog = Catalog::load(&db, &json, result.element).unwrap();
            let mut inventory = sample(&catalog, &have).unwrap();
            for id in subs {
                let uid = inventory.weapons.iter().find(|w| w.id == id && !inventory.locked_subs.contains(&w.uid)).unwrap().uid;
                inventory.locked_subs.push(uid);
            }
            let known = catalog.build_for(&inventory, raid, plan != Plan::Normal, Search::Bounded, plan).unwrap();
            assert!(result.build.priority >= known.priority, "{raid} {plan:?}: {:?} < {:?}", result.build.priority, known.priority);
        }
    }

    /// Black Dragon's Maw has two skills with the same amount, and one of them has a cost that isn't rated.
    #[test]
    fn the_skill_that_counts_is_the_one_named() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pipeline/out");
        let db = Connection::open_with_flags(dir.join("game.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let json: String = db.query_row("SELECT value FROM meta WHERE key='composition'", [], |r| r.get(0)).unwrap();
        let raid = "tiamat-aura-omega-impossible";
        assert!(recommend(&db, &json, raid, Plan::Auto).unwrap().build.evaluation.is_some());
        let owned = sample_collection(&db).unwrap();
        // The order of a weapon's skills differs from load to load.
        for _ in 0..8 {
            // The top grid varies by pack. Include a copy explicitly to test both skills on every load.
            let mut catalog = Catalog::load(&db, &json, Element::Fire).unwrap();
            catalog.explain = true;
            let mut inventory = sample(&catalog, &owned).unwrap();
            let uid = inventory.weapons.iter().find(|w| w.id == "1040911400").unwrap().uid;
            inventory.locked_subs.push(uid);
            let mut result = catalog.build_for(&inventory, raid, true, Search::Bounded, Plan::Auto).unwrap();
            complete(&db, &mut result, Element::Fire, true).unwrap();
            let evaluation = result.evaluation.unwrap();
            let atk: Vec<_> = evaluation.effects.iter()
                .filter(|e| e.source.id == "1040911400" && e.domain == Some(evaluation::Domain::NormalAtk)).collect();
            assert!(atk.iter().any(|e| e.credit.is_some()), "Might must count");
            assert!(atk.iter().any(|e| e.credit.is_none()), "Bloodshed must be withheld");
            for e in atk {
                let name = if e.credit.is_some() { "Inferno's Might" } else { "Inferno's Bloodshed" };
                assert_eq!(e.source.ability.as_deref(), Some(name));
            }
        }
    }
}
