//! Every raid with wiki teams: how often each kind of difference shows up.
use rusqlite::Connection;
use siero_core::compare::compare_raid_some;
use std::collections::BTreeMap;

fn main() {
    let game = Connection::open("pipeline/out/game.sqlite").unwrap();
    let raids: Vec<String> = game.prepare("SELECT DISTINCT raid_id FROM reference_teams").unwrap()
        .query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let (mut teams, mut misses, mut weaker) = (0, Vec::new(), Vec::new());
    // Plausibility: our best team vs theirs, by our own math. Real teams for the same raid
    // shouldn't be far apart; a big gap means our math is inflated somewhere.
    let mut ratios: Vec<(f64, String)> = Vec::new();
    // ...and on wiki teams we can read almost fully, where a gap points at our math, not our reading
    let mut read_ratios: Vec<f64> = Vec::new();
    let mut unread_counts: Vec<u32> = Vec::new();
    for raid in &raids {
        // one full-auto and one speed team per raid keeps this quick
        let report = compare_raid_some(&game, raid, 1).unwrap();
        for t in report.iter().filter(|t| t.setup == "fa").take(1).chain(report.iter().filter(|t| t.setup != "fa").take(1)) {
            teams += 1;
            if t.wiki_score > 0.0 {
                ratios.push((t.our_score / t.wiki_score, format!("{raid} [{}]", t.setup)));
                unread_counts.push(t.wiki_unread);
                if t.wiki_unread <= 12 { read_ratios.push(t.our_score / t.wiki_score); }
            }
            // one line per team, for usage studies: raid, setup, our party, their party
            if std::env::var("SIERO_DUMP").is_ok() {
                eprintln!("PARTY\t{raid}\t{}\t{}\t{}", t.setup, t.our_party_ids.join(","), t.wiki_party_ids.join(","));
            }
            for n in &t.notes {
                let k = if n.verdict.starts_with("Better by our own math") { "engine missed a better pick" }
                    else if n.unread > 0 { "not readable yet" }
                    else if n.verdict.starts_with("About the same") { "about the same job" }
                    else { "weaker, fully read" };
                *kinds.entry(format!("{} / {}", n.kind, k)).or_default() += 1;
                if k == "engine missed a better pick" { misses.push(format!("{raid}: {} ({:+.1}%)", n.name, n.swap_delta)); }
                if n.kind == "character" && k == "weaker, fully read" { weaker.push(format!("{raid} [{}]: {} ({:+.1}%) {} | ours: {:?}", t.setup, n.name, n.swap_delta, n.verdict, t.our_party)); }
            }
        }
    }
    println!("{} raids, {} teams compared", raids.len(), teams);
    for (k, n) in &kinds { println!("  {k:<45} {n}"); }
    ratios.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    if !ratios.is_empty() {
        let med = ratios[ratios.len() / 2].0;
        let over = ratios.iter().filter(|r| r.0 > 1.5).count();
        println!("plausibility: ours/wiki median {med:.2}x, max {:.2}x, over 1.5x: {over}/{}", ratios.last().unwrap().0, ratios.len());
        for (r, name) in ratios.iter().rev().take(5) { println!("  {r:.2}x  {name}"); }
        read_ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
        unread_counts.sort();
        println!("  wiki teams' unread effects: median {}, fewest {}", unread_counts[unread_counts.len() / 2], unread_counts[0]);
        if !read_ratios.is_empty() {
            println!("  well-read wiki teams (<= 12 unread): {} teams, median {:.2}x", read_ratios.len(), read_ratios[read_ratios.len() / 2]);
        }
    }
    println!("characters judged weaker:"); for w in &weaker { println!("  {w}"); }
    println!("missed picks:"); for m in misses.iter().take(15) { println!("  {m}"); }
}
