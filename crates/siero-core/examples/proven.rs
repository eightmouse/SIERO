//! The proven-team builder on simulated collections: everything in the pack except a
//! share of what wiki teams use (a newer account missing popular pieces); weapons
//! owned three times each. Prints how many party, grid and summon slots were kept,
//! swapped or left open, and whether the adapted teams still cover what each raid
//! needs. With a raid id, prints its best two teams in full.
//! Usage: cargo run --release --example proven [-- <raid id>]
use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use siero_core::compare::DamageScorer;
use siero_core::proven::{proven_teams, Collection, Knowledge, ProvenTeam, Slot};

/// Small deterministic hash, so a collection is the same every run.
fn keep(id: &str, salt: u64, drop_pct: u64) -> bool {
    let mut h: u64 = 1469598103934665603 ^ salt;
    for b in id.bytes() { h = (h ^ b as u64).wrapping_mul(1099511628211); }
    h % 100 >= drop_pct
}

fn list(game: &Connection, sql: &str) -> Vec<String> {
    game.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect()
}

fn used(game: &Connection, col: &str) -> HashSet<String> {
    list(game, &format!("SELECT {col} FROM reference_teams")).iter()
        .flat_map(|s| {
            let v: serde_json::Value = serde_json::from_str(s).unwrap_or_default();
            if v.is_array() { v.as_array().unwrap().clone() } else { vec![v] }
        })
        .filter_map(|c| c["id"].as_str().map(str::to_string)).collect()
}

fn collection(game: &Connection, salt: u64, drop: u64) -> Collection {
    let (uc, uw) = (used(game, "characters"), used(game, "weapons"));
    let mut us = used(game, "subs");
    us.extend(used(game, "main_summon"));
    let pick = |all: Vec<String>, u: &HashSet<String>| -> Vec<String> { all.into_iter().filter(|c| !u.contains(c) || keep(c, salt, drop)).collect() };
    Collection {
        characters: pick(list(game, "SELECT id FROM characters WHERE rarity = 'SSR'"), &uc).into_iter().collect(),
        weapons: pick(list(game, "SELECT id FROM weapons WHERE rarity = 'SSR'"), &uw).into_iter().map(|w| (w, 3)).collect::<HashMap<_, _>>(),
        summons: pick(list(game, "SELECT id FROM summons WHERE rarity = 'SSR'"), &us).into_iter().collect(),
    }
}

fn show(label: &str, slots: &[Slot]) {
    for s in slots {
        match s {
            Slot::Kept { name, .. } => println!("   {label:7} kept     {name}"),
            Slot::Swapped { wiki, name, why, .. } => println!("   {label:7} swapped  {wiki} -> {name}: {why}"),
            Slot::Open { wiki } => println!("   {label:7} OPEN     {wiki} (nothing owned fits)"),
        }
    }
}

fn main() {
    let game = Connection::open("pipeline/out/game.sqlite").unwrap();
    let know = Knowledge::load(&game).unwrap();
    let raids = list(&game, "SELECT DISTINCT raid_id FROM reference_teams ORDER BY raid_id");

    if let Some(raid) = std::env::args().nth(1) {
        let have = collection(&game, 7, 50);
        let mut teams = proven_teams(&game, &know, &raid, &have).unwrap();
        DamageScorer::new(&game, &raid).unwrap().rank(&mut teams).unwrap();
        for t in teams.iter().take(2) {
            println!("== {} [{}] · {} · {} · damage/turn by our formula {:.0}", t.title, t.setup.join(", "), t.class, t.mc_skills.join(", "), t.damage.unwrap_or(0.0));
            show("party", &t.slots);
            show("grid", &t.weapons);
            show("summon", &t.summons);
            println!("   covers {:?}; missing {:?} (wiki team covered {})", t.covered, t.missing, t.wiki_covered);
            if !t.comments.is_empty() { println!("   wiki notes: {}", t.comments.replace('\n', " ")); }
            println!();
        }
        return;
    }

    for drop in [30u64, 60] {
        let mut c: HashMap<&str, [usize; 3]> = HashMap::new();
        let (mut full, mut kept_req, mut wiki_req, mut n) = (0, 0usize, 0usize, 0);
        for salt in 1..=3u64 {
            let have = collection(&game, salt, drop);
            for raid in &raids {
                let mut teams = proven_teams(&game, &know, raid, &have).unwrap();
                DamageScorer::new(&game, raid).unwrap().rank(&mut teams).unwrap();
                let Some(t): Option<&ProvenTeam> = teams.first() else { continue };
                n += 1;
                for (label, slots) in [("party", &t.slots), ("grid", &t.weapons), ("summons", &t.summons)] {
                    let e = c.entry(label).or_default();
                    for s in slots.iter() {
                        e[match s { Slot::Kept { .. } => 0, Slot::Swapped { .. } => 1, Slot::Open { .. } => 2 }] += 1;
                    }
                }
                full += t.missing.is_empty() as usize;
                kept_req += t.covered.len();
                wiki_req += t.wiki_covered;
            }
        }
        println!("missing {drop}% of what wiki teams use ({n} raid builds over 3 collections):");
        for label in ["party", "grid", "summons"] {
            let e = c[label];
            let t = (e[0] + e[1] + e[2]).max(1) as f64;
            println!("  {label:8} {:.0}% kept, {:.0}% swapped, {:.0}% open", 100.0 * e[0] as f64 / t, 100.0 * e[1] as f64 / t, 100.0 * e[2] as f64 / t);
        }
        println!("  raid needs covered: all of them in {:.0}% of builds; {} of the {} the wiki's own teams covered", 100.0 * full as f64 / n as f64, kept_req, wiki_req);
    }
}
