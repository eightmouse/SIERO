//! Prints the grid the engine picks for a fire team against Tiamat Omega,
//! under an Omega summon and under an Optimus summon.
//!     cargo run -p siero-core --example grid -- pipeline/out/game.sqlite
use rusqlite::Connection;
use siero_core::engine::{load_weapons, optimize, summon_auras, Context};
use siero_core::model::Element;

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "pipeline/out/game.sqlite".into());
    let game = Connection::open(path).expect("pack");
    let all = load_weapons(&game, Element::Fire).expect("weapons");
    // A generous sample collection: two copies of every fire SSR weapon.
    let owned: Vec<_> = all.iter().flat_map(|w| [w.clone(), w.clone()]).collect();
    println!("{} fire SSR weapons, {} with every skill readable", all.len(), all.iter().filter(|w| w.unread_skills == 0).count());

    for (label, summon) in [("Colossus Omega (Omega summon)", "2040034000"), ("Agni (Optimus summon)", "2040094000")] {
        let mut auras = summon_auras(&game, summon, "main").unwrap();
        auras.extend(summon_auras(&game, summon, "main").unwrap()); // friend brings the same summon
        let ctx = Context {
            element: Element::Fire, foe: Some(Element::Wind), base_atk: 9_000.0, summon_atk: 6_000.0,
            hp: 1.0, auras, main_types: vec![], enemy_def: 10.0, survival_weight: 0.0, party_specialties: vec![], party_races: vec![], threats: Default::default(),
        };
        let (grid, b) = optimize(&owned, &ctx);
        println!("\n== Main + support: {label}");
        for w in &grid {
            let tags: Vec<String> = w.bonuses.iter().map(|x| format!("{} {} {:.1}", x.group, x.stat, x.value)).collect();
            println!("  {:<34} SL{:<2} {}{}", w.name, w.skill_level, tags.join(", "), if w.unread_skills > 0 { "  [some skills not read]" } else { "" });
        }
        println!("  ATK buckets: normal {:.0}%  omega {:.0}%  ex {:.0}%  elemental {:.0}%   DA {:.1}%  TA {:.1}%",
            b.normal, b.omega, b.ex, b.elemental, b.double_attack, b.triple_attack);
        println!("  per hit {:.0} raw -> {:.0} after soft cap, {:.2} hits/turn, {:.0} per turn", b.raw_per_hit, b.capped_per_hit, b.expected_hits, b.per_turn);
    }
}
