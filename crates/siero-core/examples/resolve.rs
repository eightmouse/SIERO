//! Resolves a list of registered copies against a pack, for checks and measurements.
//!
//!     cargo run --release -p siero-core --example resolve -- <pack> < copies.json
//!
//! The input is a list of {"kind", "id", "changes"}. The Inventory is temporary, and the pack is
//! opened read-only. Prints the resolved copies as JSON, and timings to stderr.
use siero_core::composition::assumptions::Rules;
use siero_core::inventory::{Change, Items, Kind, Store};
use std::collections::HashMap;
use std::time::Instant;

fn main() {
    let pack = std::env::args().nth(1).expect("usage: resolve <pack> < copies.json");
    let game = rusqlite::Connection::open_with_flags(pack, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let rows: Vec<serde_json::Value> = serde_json::from_reader(std::io::stdin()).unwrap();
    let mut store = Store::temporary(Items::load(&game).unwrap()).unwrap();
    let mut held: HashMap<(Kind, String), u32> = HashMap::new();
    for row in &rows {
        let (kind, id) = (Kind::parse(row["kind"].as_str().unwrap()).unwrap(), row["id"].as_str().unwrap());
        let count = held.entry((kind, id.to_string())).or_default();
        let copy = store.add(kind, id, *count).unwrap().row;
        *count += 1;
        if row["changes"].as_object().is_some_and(|c| !c.is_empty()) {
            store.update(kind, copy.uid, copy.revision, Change::from_json(&row["changes"]).unwrap()).unwrap();
        }
    }
    let start = Instant::now();
    let rules = Rules::load(&game).unwrap();
    let loaded = start.elapsed();
    let mut times = Vec::new();
    let mut result = None;
    for _ in 0..50 {
        let start = Instant::now();
        let snapshot = store.snapshot().unwrap();
        result = Some(rules.resolve(rules.catalog.resolve(&snapshot)).unwrap());
        times.push(start.elapsed());
    }
    times.sort();
    println!("{}", serde_json::to_string(&result).unwrap());
    eprintln!("{} copies. Rules loaded in {loaded:.1?}. Snapshot and resolution: median {:.2?}, p95 {:.2?}", rows.len(), times[25], times[47]);
}
