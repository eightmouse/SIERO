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
    for raid in &raids {
        // one full-auto and one speed team per raid keeps this quick
        let report = compare_raid_some(&game, raid, 1).unwrap();
        for t in report.iter().filter(|t| t.setup == "fa").take(1).chain(report.iter().filter(|t| t.setup != "fa").take(1)) {
            teams += 1;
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
    println!("characters judged weaker:"); for w in &weaker { println!("  {w}"); }
    println!("missed picks:"); for m in misses.iter().take(15) { println!("  {m}"); }
}
