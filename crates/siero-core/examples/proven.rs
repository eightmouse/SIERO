//! The proven-team builder on simulated collections: every SSR character except a
//! share of the ones wiki teams use (a newer account missing popular picks).
//! Prints how many slots were kept, swapped or left open, and whether the adapted
//! teams still cover what each raid needs. With a raid id, prints its best team.
//! Usage: cargo run --release --example proven [-- <raid id>]
use std::collections::HashSet;

use rusqlite::Connection;
use siero_core::proven::{proven_teams, Knowledge, Slot};

/// Small deterministic hash, so a collection is the same every run.
fn keep(id: &str, salt: u64, drop_pct: u64) -> bool {
    let mut h: u64 = 1469598103934665603 ^ salt;
    for b in id.bytes() { h = (h ^ b as u64).wrapping_mul(1099511628211); }
    h % 100 >= drop_pct
}

fn main() {
    let game = Connection::open("pipeline/out/game.sqlite").unwrap();
    let know = Knowledge::load(&game).unwrap();
    let all: Vec<String> = game.prepare("SELECT id FROM characters WHERE rarity = 'SSR'").unwrap()
        .query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();
    let used: HashSet<String> = game.prepare("SELECT characters FROM reference_teams").unwrap()
        .query_map([], |r| r.get::<_, String>(0)).unwrap().filter_map(Result::ok)
        .flat_map(|s| serde_json::from_str::<Vec<serde_json::Value>>(&s).unwrap_or_default())
        .filter_map(|c| c["id"].as_str().map(str::to_string)).collect();
    let raids: Vec<String> = game.prepare("SELECT DISTINCT raid_id FROM reference_teams ORDER BY raid_id").unwrap()
        .query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();

    if let Some(raid) = std::env::args().nth(1) {
        let owned: HashSet<String> = all.iter().filter(|c| !used.contains(*c) || keep(c, 7, 50)).cloned().collect();
        for t in proven_teams(&game, &know, &raid, &owned).unwrap().iter().take(2) {
            println!("== {} [{}] · {} · {}", t.title, t.setup.join(", "), t.class, t.mc_skills.join(", "));
            for s in &t.slots {
                match s {
                    Slot::Kept { name, .. } => println!("   kept     {name}"),
                    Slot::Swapped { wiki, name, why, .. } => println!("   swapped  {wiki} -> {name}: {why}"),
                    Slot::Open { wiki } => println!("   OPEN     {wiki} (nothing owned fits)"),
                }
            }
            println!("   covers {:?}; missing {:?} (wiki team covered {})", t.covered, t.missing, t.wiki_covered);
            if !t.comments.is_empty() { println!("   wiki notes: {}", t.comments.replace('\n', " ")); }
            println!();
        }
        return;
    }

    for drop in [30u64, 60] {
        let (mut kept, mut swapped, mut open, mut slots) = (0, 0, 0, 0);
        let (mut full, mut kept_req, mut wiki_req, mut n) = (0, 0usize, 0usize, 0);
        for salt in 1..=3u64 {
            let owned: HashSet<String> = all.iter().filter(|c| !used.contains(*c) || keep(c, salt, drop)).cloned().collect();
            for raid in &raids {
                let Some(t) = proven_teams(&game, &know, raid, &owned).unwrap().into_iter().next() else { continue };
                n += 1;
                for s in &t.slots {
                    slots += 1;
                    match s { Slot::Kept { .. } => kept += 1, Slot::Swapped { .. } => swapped += 1, Slot::Open { .. } => open += 1 }
                }
                full += t.missing.is_empty() as usize;
                kept_req += t.covered.len();
                wiki_req += t.wiki_covered;
            }
        }
        println!("missing {drop}% of the wiki's characters ({} raid builds over 3 collections):", n);
        println!("  slots: {:.0}% kept, {:.0}% swapped, {:.0}% open", 100.0 * kept as f64 / slots as f64, 100.0 * swapped as f64 / slots as f64, 100.0 * open as f64 / slots as f64);
        println!("  raid needs covered: all of them in {:.0}% of builds; {} of the {} the wiki's own teams covered", 100.0 * full as f64 / n as f64, kept_req, wiki_req);
    }
}
