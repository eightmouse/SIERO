//! Our picks vs the wiki's community teams for one raid.
//!     cargo run -p siero-core --example compare -- <raid id> [pack]
use rusqlite::Connection;
use siero_core::compare::compare_raid;

fn main() {
    let raid = std::env::args().nth(1).unwrap_or_else(|| "tiamat-aura-omega-impossible".into());
    let path = std::env::args().nth(2).unwrap_or_else(|| "pipeline/out/game.sqlite".into());
    let game = Connection::open(path).expect("pack");
    let report = compare_raid(&game, &raid).expect("compare");
    println!("{} wiki teams for {raid}", report.len());
    for t in report.iter().filter(|t| t.setup == "fa").take(3) {
        println!("\n== {} [{}] {}  wiki {:.0}/turn vs ours {:.0}/turn ({:+.1}%)",
            t.title, t.setup, t.clear_time, t.wiki_score, t.our_score, (t.our_score / t.wiki_score - 1.0) * 100.0);
        println!("  wiki party: {} + {}", t.wiki_mc, t.wiki_party.join(", "));
        println!("  our party:  {} + {}", t.our_mc, t.our_party.join(", "));
        println!("  wiki grid:  {}", t.wiki_grid.join(", "));
        println!("  our grid:   {}", t.our_grid.join(", "));
        for n in &t.notes { println!("   - {} ({}): {}", n.name, n.kind, n.verdict); }
        if !t.unknown.is_empty() { println!("  not in the pack: {}", t.unknown.join(", ")); }
    }
}
