//! Answers requests from lists of registered copies, for checks and measurements.
//!
//!     cargo run --release -p siero-core --example recommend -- <pack> [runs] < cases.json
//!     cargo run --release -p siero-core --example recommend -- <pack> --choices
//!     cargo run --release -p siero-core --example recommend -- --contract
//!
//! The input is a list of {"copies": [{"kind", "id", "changes"}], "request"}, or "wish" for a team
//! whose class and support summon are picked from what is available. Every Inventory is
//! temporary and the pack is opened read-only. Prints one JSON answer per line with the timings
//! in microseconds, snapshot and resolution included. The second form
//! prints what a player can state, and the third every field and code
//! an app result can contain, for src/lib/evaluation.contract.ts.
use siero_core::composition::{assumptions::Rules, personal::{self, automatic, reply::Reply}};
use siero_core::inventory::{Change, Items, Kind, Store};
use std::collections::HashMap;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let pack = args.next().expect("usage: recommend <pack> [runs] < cases.json, or recommend --contract");
    let runs: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    if pack == "--contract" {
        print!("{}", siero_core::composition::evaluation::contract());
        return;
    }
    let game = rusqlite::Connection::open_with_flags(pack, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let rules = Rules::load(&game).unwrap();
    if std::env::args().nth(2).as_deref() == Some("--choices") {
        println!("{}", serde_json::to_string(&automatic::choices(&rules)).unwrap());
        return;
    }
    let cases: Vec<serde_json::Value> = serde_json::from_reader(std::io::stdin()).unwrap();
    for case in cases {
        let mut store = Store::temporary(Items::load(&game).unwrap()).unwrap();
        let mut held: HashMap<(Kind, String), u32> = HashMap::new();
        for row in case["copies"].as_array().unwrap() {
            let (kind, id) = (Kind::parse(row["kind"].as_str().unwrap()).unwrap(), row["id"].as_str().unwrap());
            let count = held.entry((kind, id.to_string())).or_default();
            let copy = store.add(kind, id, *count).unwrap().row;
            *count += 1;
            if row["changes"].as_object().is_some_and(|c| !c.is_empty()) {
                store.update(kind, copy.uid, copy.revision, Change::from_json(&row["changes"]).unwrap()).unwrap();
            }
        }
        let mut times = Vec::new();
        if case["wish"].is_object() {
            let wish: automatic::Wish = serde_json::from_value(case["wish"].clone()).unwrap();
            let mut reply = None;
            for _ in 0..runs.max(1) {
                let start = Instant::now();
                reply = Some(Reply::new(&rules, automatic::recommend(&rules, &store.snapshot().unwrap(), &wish).unwrap()));
                times.push(start.elapsed().as_micros() as u64);
            }
            println!("{}", serde_json::json!({ "answer": reply, "times": times }));
            continue;
        }
        let request: personal::Request = serde_json::from_value(case["request"].clone()).unwrap();
        let mut answer = None;
        for _ in 0..runs.max(1) {
            let start = Instant::now();
            answer = Some(personal::recommend(&rules, &store.snapshot().unwrap(), &request).unwrap());
            times.push(start.elapsed().as_micros() as u64);
        }
        println!("{}", serde_json::json!({ "answer": answer, "times": times }));
    }
}
