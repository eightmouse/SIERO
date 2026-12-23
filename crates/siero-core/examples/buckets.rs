//! Where does the gap come from? Our grid vs a wiki grid, bucket by bucket.
use rusqlite::Connection;
use siero_core::engine::{evaluate, load_weapons_for, summon_auras, Context, GridWeapon};
use siero_core::model::Element;

fn main() {
    let game = Connection::open("pipeline/out/game.sqlite").unwrap();
    let all = load_weapons_for(&game, Element::Fire, false).unwrap();
    let pick = |names: &[&str]| -> Vec<GridWeapon> { names.iter().map(|n| all.iter().find(|w| w.name == *n).cloned().unwrap_or_else(|| { eprintln!("not loaded: {n}"); all[0].clone() })).collect() };
    let mut auras = summon_auras(&game, "2040034000", "main").unwrap();
    auras.extend(auras.clone());
    let ctx = Context { element: Element::Fire, foe: Some(Element::Wind), base_atk: 9000.0, summon_atk: 6000.0, hp: 1.0, auras, main_types: vec![], enemy_def: 10.0, survival_weight: 0.0, party_specialties: vec![], party_races: vec![], threats: Default::default() };
    let wiki = pick(&["Exo Maitrah Karuna", "Colossus Cane Ira", "Colossus Cane Ira", "Nilakantha", "Crimson Scale", "Crimson Scale", "Ultima Staff", "Scythe of Renunciation", "Altruism-Soul Staff", "Refrain of Blazing Vigor"]);
    let ours = pick(&["Scythe of Renunciation", "Crimson Scale", "Sol Remnant", "Twinpain-Wolf Gun", "Doombringer Sword", "Ultima Sword", "Scythe of Repudiation", "Overrider", "Overrider", "Overrider"]);
    for (label, g) in [("wiki", &wiki), ("ours", &ours)] {
        let b = evaluate(&g.iter().collect::<Vec<_>>(), &ctx);
        println!("{label}: base {:.0} normal {:.0}% omega {:.0}% odious {:.0}% ex {:.0}% elem {:.0}% DA {:.0} TA {:.0} raw/hit {:.0} capped/hit {:.0} hits {:.2} per turn {:.0}",
            b.base_atk, b.normal, b.omega, b.odious, b.ex, b.elemental, b.double_attack, b.triple_attack, b.raw_per_hit, b.capped_per_hit, b.expected_hits, b.per_turn);
        println!("      echo {:.0}% cap +{:.0}% supplemental {:.0} amplify {:.0}% crit {:.0}% def_ignore {:.0}% score {:.0}", b.echo, b.damage_cap, b.supplemental, b.amplify, b.crit, b.def_ignore, b.score);
        for w in g.iter() {
            println!("    {:<28} atk {:>5} SL{:<2} unread {} | {}", w.name, w.atk, w.skill_level, w.unread_skills,
                w.bonuses.iter().map(|x| format!("{}:{}:{:.1}", x.group, x.stat, x.value)).collect::<Vec<_>>().join(" "));
        }
    }
}
