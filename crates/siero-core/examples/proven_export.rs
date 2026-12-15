//! Exports the proven teams of every raid for the sample collection, as the app's
//! command returns them, for the browser preview (design/proven.json, local only),
//! and lists the art they need (design/proven_art.txt).
use std::collections::BTreeSet;

use siero_core::Database;

fn main() {
    let db = Database::open(std::path::Path::new("pipeline/out")).unwrap_or_else(|_| panic!("open pack"));
    let game = rusqlite::Connection::open("pipeline/out/game.sqlite").unwrap();
    let raids: Vec<String> = game.prepare("SELECT DISTINCT raid_id FROM reference_teams").unwrap()
        .query_map([], |r| r.get(0)).unwrap().filter_map(Result::ok).collect();
    let mut all = serde_json::Map::new();
    let mut art = BTreeSet::new();
    for raid in raids {
        let teams = db.proven_teams(&raid, 3).unwrap();
        for t in &teams {
            for s in &t.slots { if let Some(id) = s.id() { art.insert(format!("npc_t {id}")); } }
            for s in &t.weapons { if let Some(id) = s.id() { art.insert(format!("weapon_b {id}")); } }
            for s in &t.summons { if let Some(id) = s.id() { art.insert(format!("summon_b {id}")); } }
        }
        all.insert(raid, serde_json::to_value(&teams).unwrap());
    }
    std::fs::write("design/proven.json", serde_json::to_string(&all).unwrap()).unwrap();
    std::fs::write("design/proven_art.txt", art.into_iter().collect::<Vec<_>>().join("\n")).unwrap();
}
