//! Run with the JSON snapshot produced by pipeline.siero_pipeline.composition.
//! IDs here describe available inventory, never expected selections.
use rusqlite::{Connection, OpenFlags};
use siero_core::{
    composition::{Build, Catalog, CopyState, Inventory, Job, Search},
    engine::skill_level_for_uncap,
    model::Element,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

const ATUM: &str = "atum-impossible";
const IRA: &str = "colossus-ira-omega-impossible";
const RAIDS: [&str; 2] = [ATUM, IRA];

fn roster(db: &Connection, ids: &[u32]) -> BTreeMap<String, u32> {
    ids.iter()
        .map(|n| {
            let id = format!("304{n:04}000");
            let stage = db
                .query_row("SELECT max_uncap FROM characters WHERE id=?1", [&id], |r| r.get(0))
                .unwrap();
            (id, stage)
        })
        .collect()
}
fn copy(db: &Connection, id: &str, uid: u32) -> CopyState {
    let uncap = db
        .query_row("SELECT max_uncap FROM weapons WHERE id=?1", [id], |r| r.get(0))
        .unwrap();
    CopyState {
        uid,
        id: id.into(),
        uncap,
        skill_level: skill_level_for_uncap(uncap),
    }
}
fn items(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}
fn inventory(db: &Connection, ids: &[u32]) -> Inventory {
    let weapons = [
        "1040101500",
        "1040101500",
        "1040808200",
        "1040604000",
        "1040413000",
        "1040700700",
        "1040205100",
        "1040318100",
        "1040101500",
        "1040808200",
        "1040705000",
        "1040604000",
        "1040511200",
    ];
    let mains = items(&["2040002000", "2040028000"]);
    let fixed_subs = items(&["2040010000", "2040033000", "2040037000", "2040049000", "2040243000"]);
    let sub_options = items(&["2040311000", "2040236000"]);
    let summons = mains
        .iter()
        .chain(&fixed_subs)
        .chain(&sub_options)
        .map(|id| {
            let stage: u32 = db
                .query_row("SELECT min(max_uncap,5) FROM summons WHERE id=?1", [id], |r| r.get(0))
                .unwrap();
            (id.clone(), stage)
        })
        .collect();
    Inventory {
        front: roster(db, ids),
        reserves: roster(db, &[10, 526]),
        jobs: vec![
            Job {
                id: "100301_sw".into(),
                skills: items(&["Armor Break II", "Rage IV", "Dispel"]),
            },
            Job {
                id: "150301_sw".into(),
                skills: items(&["Unpredictable", "Bleak Disorder", "Dispel"]),
            },
        ],
        weapons: weapons
            .iter()
            .enumerate()
            .map(|(i, id)| copy(db, id, i as u32 + 1))
            .collect(),
        locked_subs: (1..=7).collect(),
        summons,
        mains,
        fixed_subs,
        sub_options,
        support: "2040225000".into(),
        support_stage: 4,
    }
}
fn check(inv: &Inventory, b: &Build, ca: bool) {
    assert!(inv.jobs.iter().any(|j| j.id == b.class_id && j.skills == b.skills));
    assert_eq!(
        (b.front.len(), b.reserves.len(), b.weapons.len(), b.summons.len()),
        (3, 2, 10, 8)
    );
    let mut ids = BTreeSet::new();
    for (p, domain) in b
        .front
        .iter()
        .map(|p| (p, &inv.front))
        .chain(b.reserves.iter().map(|p| (p, &inv.reserves)))
    {
        let id = p.split('[').last().unwrap().trim_end_matches(']');
        assert!(domain.contains_key(id) && ids.insert(id));
    }
    let mut uids = BTreeSet::new();
    for w in &b.weapons {
        let uid = w
            .rsplit_once('#')
            .unwrap()
            .1
            .trim_end_matches(']')
            .parse::<u32>()
            .unwrap();
        assert!(uids.insert(uid) && inv.weapons.iter().any(|x| x.uid == uid && w.contains(&x.id)));
    }
    assert!(inv.locked_subs.iter().all(|i| uids.contains(i)));
    assert!(!inv
        .locked_subs
        .iter()
        .any(|i| b.weapons[0].ends_with(&format!("#{i}]"))));
    let mut own = BTreeSet::new();
    for (i, s) in b.summons.iter().enumerate() {
        let id = s.split('[').last().unwrap().trim_end_matches(']');
        if i == 1 {
            assert_eq!(id, inv.support);
        } else {
            assert!(inv.summons.contains_key(id) && own.insert(id));
        }
        match i {
            0 => assert!(inv.mains.iter().any(|m| m == id)),
            2..=6 => assert_eq!(inv.fixed_subs[i - 2], id),
            7 => assert!(inv.sub_options.iter().any(|s| s == id)),
            _ => {}
        }
    }
    assert!(b.front.iter().all(|p| b
        .reasons
        .iter()
        .any(|reason| reason.contains(p.split('[').last().unwrap().trim_end_matches(']')))));
    assert!(
        ca || (b.strategy != "Charge Attack"
            && !b
                .reasons
                .iter()
                .any(|s| s.contains("instant charge") || s.contains("party charge +")))
    );
}
fn stress(db: &Connection, mut inv: Inventory) -> Inventory {
    inv.front = db
        .prepare("SELECT id,max_uncap FROM characters WHERE element='water' AND rarity='SSR' ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for id in db
        .prepare("SELECT id FROM weapons WHERE element='water' AND rarity='SSR' ORDER BY id LIMIT 287")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
    {
        inv.weapons.push(copy(db, &id.unwrap(), 1 + inv.weapons.len() as u32));
    }
    inv.summons = db
        .prepare("SELECT id,min(max_uncap,5) FROM summons WHERE element='water' AND rarity='SSR' ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    inv
}
fn benchmark(c: &Catalog, inv: &Inventory, name: &str, runs: usize, search: Search) {
    let mut times = Vec::new();
    let mut evaluated = 0;
    for i in 0..runs {
        let start = Instant::now();
        let b = c.build(inv, RAIDS[i % 2], i % 4 < 2, search).unwrap();
        times.push(start.elapsed().as_micros());
        evaluated += b.evaluated;
    }
    times.sort();
    println!(
        "{name}: {} characters, {} weapons, {} summons, {runs} runs, p50 {} us p95 {} us, avg {} compositions",
        inv.front.len(),
        inv.weapons.len(),
        inv.summons.len(),
        times[(runs - 1) / 2],
        times[(runs * 95).div_ceil(100) - 1],
        evaluated / runs
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let db = Connection::open_with_flags(
        args.get(2).map(String::as_str).unwrap_or("pipeline/out/game.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let json = std::fs::read_to_string(&args[1]).unwrap();
    let start = Instant::now();
    let element = args
        .windows(2)
        .find(|a| a[0] == "--element")
        .map(|pair| serde_json::from_value(serde_json::Value::String(pair[1].clone())).expect("playable element"))
        .unwrap_or(Element::Water);
    assert!(Element::PLAYABLE.contains(&element));
    let c = Catalog::load(&db, &json, element).unwrap();
    println!("catalog {} us", start.elapsed().as_micros());
    if args.get(3).is_some_and(|s| s == "--confirmed") {
        let answer = serde_json::from_reader(std::io::stdin().lock())
            .map_err(|e| format!("Invalid resolved inventory: {e}"))
            .and_then(|request| {
                let search = if args.iter().any(|s| s == "--exact") { Search::Exhaustive } else { Search::Bounded };
                let plan = args.windows(2).find(|a| a[0] == "--plan")
                    .map(|pair| serde_json::from_value(pair[1].clone().into()).expect("known plan"))
                    .unwrap_or(siero_core::composition::Plan::Auto);
                let build = c.prepare_for(&db, request, plan, search)?;
                let first = build()?;
                if let Some(pair) = args.windows(2).find(|a| a[0] == "--runs") {
                    let runs = pair[1].parse::<usize>().unwrap();
                    let mut times = Vec::new();
                    for _ in 0..runs {
                        let start = Instant::now();
                        let repeat = build()?;
                        times.push(start.elapsed().as_micros());
                        assert_eq!(repeat, first);
                    }
                    println!("{}", serde_json::to_string(&times).unwrap());
                }
                Ok(first)
            });
        println!("{}", serde_json::to_string(&answer).unwrap());
        return;
    }
    if args.get(3).is_some_and(|s| s == "--scale") {
        for line in std::io::stdin().lines() {
            let (own, raid, ca, exact, runs): (Inventory, String, bool, bool, usize) =
                serde_json::from_str(&line.unwrap()).unwrap();
            let answer = c.build(&own, &raid, ca, Search::Bounded);
            if let Ok(ref b) = answer {
                check(&own, b, ca);
            }
            if exact {
                let control = c.build(&own, &raid, ca, Search::Exhaustive);
                assert_eq!(
                    answer.as_ref().map(|b| &b.priority),
                    control.as_ref().map(|b| &b.priority)
                );
            }
            let mut times = Vec::new();
            for _ in 0..runs {
                let start = Instant::now();
                let repeat = c.build(&own, &raid, ca, Search::Bounded);
                times.push(start.elapsed().as_micros());
                assert_eq!(repeat, answer);
            }
            println!("{}", serde_json::to_string(&(answer, times)).unwrap());
        }
        return;
    }
    if args.get(3).is_some_and(|s| s == "--fixture") {
        assert_eq!(element, Element::Water);
        let inv = inventory(&db, &[1, 7, 49, 116, 138, 159, 286, 348]);
        println!("{}", serde_json::to_string(&inv).unwrap());
        return;
    }
    if args.get(3).is_some_and(|s| s == "--batch") {
        for line in std::io::stdin().lines() {
            let (own, raid, ca): (Inventory, String, bool) = serde_json::from_str(&line.unwrap()).unwrap();
            let pair = [Search::Bounded, Search::SingleStart].map(|mode| {
                let result = c.build(&own, &raid, ca, mode);
                if let Ok(ref b) = result {
                    check(&own, b, ca);
                }
                result
            });
            let exact = c.build(&own, &raid, ca, Search::Exhaustive);
            assert_eq!(
                pair[0].as_ref().ok().map(|b| &b.priority),
                exact.as_ref().ok().map(|b| &b.priority)
            );
            println!("{}", serde_json::to_string(&pair).unwrap());
        }
        return;
    }
    if args.len() > 4 {
        let own: Inventory = serde_json::from_str(&std::fs::read_to_string(&args[3]).unwrap()).unwrap();
        let result = c.build(&own, &args[4], !args.iter().any(|a| a == "--no-ca"), Search::Bounded);
        println!("{}", serde_json::to_string_pretty(&result).unwrap());
        return;
    }
    assert_eq!(element, Element::Water);
    let balanced = [1, 7, 49, 116, 138, 159, 286, 348];
    let inv = inventory(&db, &balanced);
    let inventories = [
        balanced.to_vec(),
        vec![1, 7, 49, 54, 138, 323, 348, 159],
        vec![54, 138, 159, 190, 224, 286, 323, 348],
        vec![7, 23, 54, 138, 159, 323, 348, 384],
        vec![54, 138, 286],
        vec![1, 49],
    ];
    let (mut verified, mut equivalent, mut declined, mut baseline) = (0, 0, 0, 0);
    for (k, ids) in inventories.iter().enumerate() {
        let mut own = inventory(&db, ids);
        if k == 3 {
            own.mains.truncate(1);
            own.jobs.remove(0);
        }
        for raid in RAIDS {
            for ca in [true, false] {
                let answer = c.build(&own, raid, ca, Search::Bounded);
                let exact = c.build(&own, raid, ca, Search::Exhaustive);
                assert_eq!(answer.is_ok(), exact.is_ok());
                match answer {
                    Ok(b) => {
                        check(&own, &b, ca);
                        verified += 1;
                        if b.priority == exact.unwrap().priority {
                            equivalent += 1;
                        }
                        if c.build(&own, raid, ca, Search::SingleStart)
                            .is_ok_and(|s| s.priority == b.priority)
                        {
                            baseline += 1;
                        }
                        if k == 0 || k == 3 && raid == IRA && !ca {
                            println!("{raid} ca={ca} pool={k} {}", serde_json::to_string(&b).unwrap());
                        }
                    }
                    Err(reason) => {
                        declined += 1;
                        println!("declined {raid} {k} {ca} {reason}");
                    }
                }
            }
        }
    }
    println!(
        "development: {verified} builds, {declined} declined, {equivalent} equal best, standalone gear {baseline}"
    );
    assert_eq!((verified, declined, equivalent), (20, 4, 20));
    // Inventory perturbations. No reference rows, ranks or expected lineups.
    let mut cases = Vec::new();
    let varied = [
        1, 7, 23, 49, 54, 116, 138, 159, 190, 213, 224, 286, 323, 348, 379, 384, 439, 492, 566, 147,
    ];
    for i in 0..30 {
        let ids: Vec<_> = (0..8)
            .map(|j| varied[(i * 3 + j * if i < 20 { 7 } else { 9 }) % varied.len()])
            .collect();
        let mut v = inventory(&db, &ids);
        if i % 3 == 1 {
            v.jobs.truncate(1);
        }
        if i % 3 == 2 {
            v.mains.remove(0);
        }
        if i % 5 == 1 {
            v.sub_options.remove(0);
        }
        cases.push((v, RAIDS[i % 2], i % 4 < 2));
    }
    let mut outputs = Vec::new();
    let mut recovered = 0;
    for (i, (v, raid, ca)) in cases.iter().enumerate() {
        let exact = c.build(v, raid, *ca, Search::Exhaustive);
        let answer = c.build(v, raid, *ca, Search::Bounded);
        assert_eq!(answer.is_ok(), exact.is_ok());
        let b = match answer {
            Ok(b) => b,
            Err(e) => {
                println!("abstention {i} {raid} {ca} {e}");
                continue;
            }
        };
        assert_eq!(b.priority, exact.unwrap().priority);
        check(v, &b, *ca);
        if i < 10 {
            let mut lost = v.clone();
            let id = b.front[0].split('[').last().unwrap().trim_end_matches(']');
            lost.front.remove(id);
            let replacement = c.build(&lost, raid, *ca, Search::Bounded);
            let control = c.build(&lost, raid, *ca, Search::Exhaustive);
            assert_eq!(
                replacement.as_ref().ok().map(|b| &b.priority),
                control.as_ref().ok().map(|b| &b.priority)
            );
            match replacement {
                Ok(alt) => {
                    check(&lost, &alt, *ca);
                    assert!(alt.reasons.iter().all(|line| !line.contains(id)));
                    println!("removed {i} {id}: {}", serde_json::to_string(&alt).unwrap());
                    recovered += 1;
                }
                Err(reason) => println!("declined removal {i} {id} {reason}"),
            }
        }
        println!("review {i} {raid} ca={ca} {}", serde_json::to_string(&b).unwrap());
        outputs.push(b);
    }
    assert!(recovered >= 9);
    println!("variations: {} exact matches, {recovered}/10 removals", outputs.len());
    for i in 0..10 {
        let mut bad = inv.clone();
        match i {
            0 => bad.jobs.clear(),
            1 => bad.front.clear(),
            2 => bad.weapons.truncate(9),
            3 => bad.summons.clear(),
            4 => bad.support.clear(),
            5 => bad.weapons[1].uid = 1,
            6 => bad.weapons[0].skill_level = 1,
            7 => bad.reserves.clear(),
            8 => bad.jobs.iter_mut().for_each(|j| j.skills.push("unknown".into())),
            _ => bad.fixed_subs[0] = bad.fixed_subs[1].clone(),
        }
        assert!(c.build(&bad, ATUM, true, Search::Bounded).is_err());
    }
    println!("blocked: 10/10");
    let mut wrong_stage = inv.clone();
    wrong_stage.front = roster(&db, &[54, 138, 286]);
    *wrong_stage.front.values_mut().next().unwrap() = 0;
    assert!(c.build(&wrong_stage, ATUM, true, Search::Bounded).is_err());
    let mut missing = inv.clone();
    missing.front = roster(&db, &[23, 116, 379]);
    assert!(c.build(&missing, ATUM, true, Search::Bounded).is_err());
    missing.front = roster(&db, &[1, 7, 49]);
    assert!(c.build(&missing, IRA, true, Search::Bounded).is_ok());
    assert!(c.build(&missing, IRA, false, Search::Bounded).is_err());
    assert!(c.build(&inv, "unknown", true, Search::Bounded).is_err());
    let mut stale: serde_json::Value = serde_json::from_str(&json).unwrap();
    stale["built_at"] = "different pack".into();
    assert!(Catalog::load(&db, &stale.to_string(), Element::Water).is_err());
    println!("eligibility: 5/5");
    // Let the two free grid slots decide whether a charge source has a payoff.
    let mut flexible = inv.clone();
    flexible.locked_subs[2] = 11;
    flexible.front = roster(&db, &[7, 23, 66]);
    flexible.jobs.remove(0);
    // A gauge supplier plus a grid, with no active payoff, is insufficient.
    assert!(c.build(&flexible, IRA, true, Search::Bounded).is_err());
    flexible.front = roster(&db, &[7, 49, 66]);
    let paired = c.build(&flexible, IRA, true, Search::Bounded).unwrap();
    check(&flexible, &paired, true);
    let single = c.build(&flexible, IRA, true, Search::SingleStart);
    assert_eq!(
        paired.priority,
        c.build(&flexible, IRA, true, Search::Exhaustive).unwrap().priority
    );
    println!(
        "flexible single={} joint {}",
        single.is_ok(),
        serde_json::to_string(&paired).unwrap()
    );
    flexible.weapons.retain(|w| w.uid != 3 && w.uid != 10);
    assert!(c.build(&flexible, IRA, true, Search::Bounded).is_err());
    let runs = std::env::var("SIERO_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let mut extra = inv.clone();
    extra.reserves.extend(roster(&db, &[23]));
    extra.weapons[8].uncap = 0;
    let chosen = c.build(&extra, IRA, true, Search::Bounded).unwrap();
    check(&extra, &chosen, true);
    assert!(chosen.weapons.iter().all(|w| !w.ends_with("#9]")));
    assert_eq!(
        chosen.priority,
        c.build(&extra, IRA, true, Search::Exhaustive).unwrap().priority
    );
    let mut lost = inv.clone();
    lost.weapons.retain(|w| w.uid != 8);
    let replacement = c.build(&lost, ATUM, false, Search::Bounded).unwrap();
    check(&lost, &replacement, false);
    assert!(replacement.reasons.iter().all(|t| !t.contains("Cranium Mare")));
    println!("lost-hand {}", serde_json::to_string(&replacement).unwrap());
    let mut wider = inv.clone();
    wider.front = roster(&db, &varied);
    let mut matched = 0;
    for r in RAIDS {
        for ca in [true, false] {
            let b = c.build(&wider, r, ca, Search::Bounded).unwrap();
            let exact = c.build(&wider, r, ca, Search::Exhaustive).unwrap();
            if b.priority == exact.priority {
                matched += 1;
            } else {
                println!(
                    "different {:?} {:?} versus {:?} {:?}",
                    b.front, b.priority, exact.front, exact.priority
                );
            }
            println!(
                "pruning {r} {ca} {} / {} equal {}",
                b.evaluated,
                exact.evaluated,
                b.priority == exact.priority
            );
        }
    }
    println!("pruned: {matched}/4");
    benchmark(&c, &inv, "small", runs, Search::Bounded);
    benchmark(&c, &inv, "standalone", runs, Search::SingleStart);
    benchmark(&c, &wider, "wide exact", runs, Search::Exhaustive);
    benchmark(&c, &wider, "wide bounded", runs, Search::Bounded);
    let large = stress(&db, inv.clone());
    println!(
        "stress-sample {}",
        serde_json::to_string(&c.build(&large, IRA, true, Search::Bounded).unwrap()).unwrap()
    );
    benchmark(&c, &large, "large", runs, Search::Bounded);
    benchmark(&c, &lost, "edit rebuild", runs, Search::Bounded);
}
