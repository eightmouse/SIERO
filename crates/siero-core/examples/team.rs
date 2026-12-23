//! Full sample team for Tiamat Omega (Impossible): grid, then party.
//!     cargo run -p siero-core --example team -- pipeline/out/game.sqlite
use rusqlite::Connection;
use siero_core::engine::{load_weapons, optimize, summon_auras, Context};
use siero_core::model::Element;
use siero_core::party::{contributions, load_members, optimize_party, Member};

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "pipeline/out/game.sqlite".into());
    let game = Connection::open(path).expect("pack");
    let weapons = load_weapons(&game, Element::Fire).unwrap();
    let mut auras = summon_auras(&game, "2040034000", "main").unwrap();
    auras.extend(summon_auras(&game, "2040034000", "main").unwrap());
    let ctx = Context { element: Element::Fire, foe: Some(Element::Wind), base_atk: 9_000.0, summon_atk: 6_000.0,
                        hp: 1.0, auras, main_types: vec![], enemy_def: 10.0, survival_weight: 0.0, party_specialties: vec![], party_races: vec![], threats: Default::default() };
    let (grid, gb) = optimize(&weapons, &ctx);
    println!("Grid: {}", grid.iter().map(|w| w.name.as_str()).collect::<Vec<_>>().join(", "));

    let members = load_members(&game, Element::Fire).unwrap();
    println!("{} fire SSR characters loaded", members.len());
    let mc = Member { id: "mc".into(), name: "MC".into(), atk: 8_000.0, base_da: 7.0, base_ta: 3.0, ougi_multiplier: 450.0, ougi_cap: 0.0, specialty: vec![], race: vec!["other".into(), "main_character".into()], effects: vec![], unmodelled: 0 };
    for (label, weight) in [("damage first", 0.0), ("safer on auto", 0.6)] {
        let (team, pb) = optimize_party(&mc, &members, &gb, 10.0, weight, &ctx.threats);
        println!("\n== Party, {label}: {:.0} dmg/turn, survival {:.1}, boss DEF down {:.0}%", pb.per_turn, pb.survival, pb.def_down);
        for (m, share) in team.iter().zip(&pb.shares) {
            let lines: Vec<String> = contributions(m).iter().take(4).map(|c| format!("{} {:.0}{} ({:.0}% up)", c.label, c.value, c.unit, c.uptime * 100.0)).collect();
            println!("  {:<22} {:>4.0}% of damage | {}", m.name, share * 100.0, lines.join("; "));
        }
    }
}
