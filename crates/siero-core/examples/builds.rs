//! Full builds, ours next to the wiki's, for a few raids (for a player to judge).
//! Usage: cargo run --release --example builds -- <raid id> [<raid id> ...]
use rusqlite::Connection;
use siero_core::compare::compare_raid_some;

fn main() {
    let game = Connection::open("pipeline/out/game.sqlite").unwrap();
    for raid in std::env::args().skip(1) {
        let report = compare_raid_some(&game, &raid, 1).unwrap();
        // the wiki's first full-auto team, else its first team
        let Some(t) = report.iter().find(|t| t.setup == "fa").or(report.first()) else { continue };
        println!("=== {raid} · {} · {} · wiki clear {}", t.title, if t.setup == "fa" { "full auto" } else { "manual" }, t.clear_time);
        println!("MC      wiki: {}\n        ours: {}", t.wiki_mc, t.our_mc);
        println!("PARTY   wiki: {}\n        ours: {}", t.wiki_party.join(", "), t.our_party.join(", "));
        println!("GRID    wiki: {}\n        ours: {}", t.wiki_grid.join(" | "), t.our_grid.join(" | "));
        println!("SCORE   wiki {:.0} · ours {:.0} ({:+.1}% by our math)", t.wiki_score, t.our_score, (t.our_score / t.wiki_score - 1.0) * 100.0);
        for l in &t.wiki_detail { println!("  wiki {l}"); }
        for l in &t.our_detail { println!("  ours {l}"); }
        if !t.unknown.is_empty() { println!("UNKNOWN to us: {}", t.unknown.join(", ")); }
        for n in t.notes.iter().take(8) { println!("  note: {} [{}] {}", n.name, n.kind, n.verdict); }
        println!();
    }
}
