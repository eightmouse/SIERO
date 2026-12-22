//! Display evidence the pack keeps in its metadata: how sure each raid value is, and pictures
//! filed under another number. Nothing here reaches the engine.
//!
//! The raid contract is the agreed `raid_info_field` and `raid_info_observation` rows stored as
//! one JSON value until those tables are approved. An absent, malformed or foreign contract gives
//! no states, which the interface shows as "not recorded".
use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One source's value where sources disagree.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Observed {
    pub value: Value,
    /// "pack_snapshot" or "rendered_page".
    pub source: String,
    pub observed_at: Option<String>,
}

/// What is known about one raid value beyond the value itself.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct FieldState {
    /// The checked page gives no figure. That page and snapshot only, never "none required".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unpublished: bool,
    /// Sources that disagree. The raid keeps its own value; none of these is preferred.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflict: Vec<Observed>,
    /// Worked out from a formula rather than stated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derived: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct RaidStates {
    #[serde(flatten)]
    pub fields: BTreeMap<String, FieldState>,
    /// A separate "should be enough" figure, never a substitute for the minimum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub honors_rec: Option<i64>,
}

#[derive(Deserialize)]
struct Contract {
    version: u32,
    built_at: String,
    raid_info_field: Vec<Field>,
    raid_info_observation: Vec<Observation>,
    blue_honors_rec: BTreeMap<String, i64>,
}

#[derive(Deserialize)]
struct Field {
    raid_id: String,
    field: String,
    availability: String,
    agreement: Option<String>,
}

#[derive(Deserialize)]
struct Observation {
    raid_id: String,
    field: String,
    value: Value,
    #[serde(default)]
    derived: bool,
    source_kind: String,
    observed_at: Option<String>,
}

fn meta(game: &Connection, key: &str) -> Option<String> {
    game.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional().ok().flatten()
}

/// States by raid, for the pack they were built with.
pub fn load(game: &Connection) -> BTreeMap<String, RaidStates> {
    let contract = meta(game, "raid_info_contract").and_then(|json| serde_json::from_str::<Contract>(&json).ok());
    match contract {
        Some(c) if c.version == 1 && meta(game, "built_at").as_ref() == Some(&c.built_at) => states(c),
        _ => BTreeMap::new(),
    }
}

fn states(contract: Contract) -> BTreeMap<String, RaidStates> {
    let mut out: BTreeMap<String, RaidStates> = BTreeMap::new();
    for row in contract.raid_info_field {
        // The recommended figure is reported by its own value below.
        if row.field == "blue_honors_rec" {
            continue;
        }
        let seen = || contract.raid_info_observation.iter().filter(|o| o.raid_id == row.raid_id && o.field == row.field);
        let mut state = FieldState { unpublished: row.availability == "unpublished", ..Default::default() };
        // Refined values keep their observations too; only a conflict means sources disagree.
        if row.agreement.as_deref() == Some("conflict") {
            state.conflict = seen().filter(|o| !o.derived)
                .map(|o| Observed { value: o.value.clone(), source: o.source_kind.clone(), observed_at: o.observed_at.clone() }).collect();
        }
        state.derived = seen().find(|o| o.derived).and_then(|o| o.value.as_str().map(str::to_owned));
        if state != FieldState::default() {
            out.entry(row.raid_id).or_default().fields.insert(row.field, state);
        }
    }
    for (raid, honors) in contract.blue_honors_rec {
        out.entry(raid).or_default().honors_rec = Some(honors);
    }
    out
}

/// Weapon catalog IDs whose picture is filed under another number. Display only: the catalog ID
/// stays the item's identity everywhere.
pub fn weapon_pictures(game: &Connection) -> BTreeMap<String, String> {
    #[derive(Deserialize)]
    struct Aliases {
        version: u32,
        weapons: BTreeMap<String, String>,
    }
    meta(game, "art_aliases").and_then(|json| serde_json::from_str::<Aliases>(&json).ok())
        .filter(|a| a.version == 1).map(|a| a.weapons).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTRACT: &str = r#"{"version":1,"built_at":"T","blue_honors_rec":{"a":250},
      "raid_info_field":[
        {"raid_id":"a","field":"join_cost","availability":"present","agreement":"conflict","derived":false},
        {"raid_id":"a","field":"host_cost","availability":"present","agreement":"refined","derived":false},
        {"raid_id":"a","field":"players","availability":"present","agreement":"agreed","derived":false},
        {"raid_id":"a","field":"blue_pct","availability":"unpublished","agreement":null,"derived":true},
        {"raid_id":"a","field":"blue_honors_rec","availability":"present","agreement":"single_source","derived":false},
        {"raid_id":"b","field":"blue_honors","availability":"unpublished","agreement":null,"derived":false},
        {"raid_id":"c","field":"players","availability":"not_acquired","agreement":null,"derived":false}],
      "raid_info_observation":[
        {"raid_id":"a","field":"join_cost","value":"5 EP","source_kind":"pack_snapshot","observed_at":null},
        {"raid_id":"a","field":"join_cost","value":"3 EP","source_kind":"rendered_page","observed_at":"2026-12-21T16:08:34+00:00"},
        {"raid_id":"a","field":"host_cost","value":"old","source_kind":"pack_snapshot","observed_at":null},
        {"raid_id":"a","field":"blue_pct","value":"8%","derived":true,"source_kind":"template_formula","observed_at":null}]}"#;

    fn pack(contract: Option<&str>, built_at: &str) -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL)").unwrap();
        db.execute("INSERT INTO meta VALUES ('built_at', ?1)", [built_at]).unwrap();
        if let Some(json) = contract {
            db.execute("INSERT INTO meta VALUES ('raid_info_contract', ?1)", [json]).unwrap();
        }
        db
    }

    #[test]
    fn each_kind_of_evidence_stays_distinct() {
        let all = load(&pack(Some(CONTRACT), "T"));
        let a = &all["a"];
        assert_eq!(a.fields["join_cost"].conflict.iter().map(|o| o.value.as_str().unwrap()).collect::<Vec<_>>(), ["5 EP", "3 EP"]);
        assert!(!a.fields.contains_key("host_cost") && !a.fields.contains_key("players"));
        assert_eq!((a.fields["blue_pct"].derived.as_deref(), a.fields["blue_pct"].conflict.len()), (Some("8%"), 0));
        assert_eq!(a.honors_rec, Some(250));
        assert!(all["b"].fields["blue_honors"].unpublished);
        assert!(!all.contains_key("c"), "not acquired is not \"not published\"");
    }

    #[test]
    fn absent_malformed_or_foreign_contracts_give_no_states() {
        assert!(load(&pack(None, "T")).is_empty());
        assert!(load(&pack(Some("{"), "T")).is_empty());
        assert!(load(&pack(Some("{}"), "T")).is_empty());
        assert!(load(&pack(Some(CONTRACT), "later")).is_empty());
        assert!(load(&pack(Some(&CONTRACT.replace("\"version\":1", "\"version\":2")), "T")).is_empty());
    }

    #[test]
    fn picture_aliases_are_optional() {
        let db = pack(None, "T");
        assert!(weapon_pictures(&db).is_empty());
        db.execute("INSERT INTO meta VALUES ('art_aliases', '{\"version\":1,\"weapons\":{\"1040019500\":\"1040008000\"}}')", []).unwrap();
        assert_eq!(weapon_pictures(&db)["1040019500"], "1040008000");
    }
}
