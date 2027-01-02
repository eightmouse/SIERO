//! Every file here is made in a new temporary folder. Nothing opens the player's own.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::json;

use super::*;

mod account;
mod import;

const V1: &str = include_str!("../../schema/user_v1.sql");

// ---- stopping the process at a chosen place ----

thread_local!(static POINTS: Cell<u32> = const { Cell::new(0) });

/// Ends the process like a kill at the n-th point, when a parent test asked for it.
pub(super) fn point(_: &str) {
    let Some(at) = std::env::var("SIERO_TEST_STOP").ok().and_then(|n| n.parse::<u32>().ok()) else { return };
    POINTS.with(|p| {
        if p.get() == at {
            std::process::exit(9);
        }
        p.set(p.get() + 1);
    });
}

/// Runs `child` in a new process on `dir`. Gives its exit code: 0 done, 9 stopped.
fn child(dir: &Path, what: &str, stop: Option<u32>) -> i32 {
    let mut c = command(dir, what);
    if let Some(n) = stop {
        c.env("SIERO_TEST_STOP", n.to_string());
    }
    c.stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().code().unwrap()
}

fn command(dir: &Path, what: &str) -> Command {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", "inventory::tests::child_process", "--nocapture"]).env("SIERO_TEST_DIR", dir).env("SIERO_TEST_DO", what);
    c
}

#[test]
fn child_process() {
    let Some(dir) = std::env::var_os("SIERO_TEST_DIR") else { return };
    let mut store = Store::open(Path::new(&dir), items());
    assert_eq!(store.storage().state, State::Ready, "{:?}", store.storage());
    let first = |s: &Store| s.snapshot().unwrap().copies.into_iter().find(|c| c.kind == Kind::Weapon).unwrap();
    match std::env::var("SIERO_TEST_DO").unwrap().as_str() {
        "open" => {}
        "add" => drop(store.add(Kind::Weapon, "w1", 1).unwrap()),
        "update" => {
            let c = first(&store);
            store.update(Kind::Weapon, c.uid, c.revision, all(full())).unwrap();
        }
        "remove" => {
            let c = first(&store);
            store.remove(Kind::Weapon, c.uid, c.revision).unwrap();
        }
        "import" => drop(store.import(&import::entries(&store)).unwrap()),
        "restore" => drop(store.restore(Kind::Weapon, 2).unwrap()),
        "take_over" => drop(store.take_over(&account::old()).unwrap()),
        "have_all" => drop(store.set_unlocks(Which::Class, &["x".into(), "y".into(), "z".into()], Some(true)).unwrap()),
        "slots" => drop(store.set_sub_aura_slots(Some(true)).unwrap()),
        "weapon_skill" => drop(store.set_weapon_skill(2, 1, Some("ca")).unwrap()),
        // Reports the save, then waits to be killed with everything still open.
        "add_and_wait" => {
            store.add(Kind::Weapon, "w1", 0).unwrap();
            println!("saved");
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
        other => panic!("{other}"),
    }
}

// ---- fixtures ----

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("siero-inventory-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
    fn file(&self) -> std::path::PathBuf {
        self.0.join(USER_FILE)
    }
    fn raw(&self) -> Connection {
        Connection::open(self.file()).unwrap()
    }
    fn open(&self) -> Store {
        Store::open(&self.0, items())
    }
    fn backups(&self, prefix: &str) -> Vec<std::path::PathBuf> {
        let Ok(entries) = std::fs::read_dir(self.0.join("backups")) else { return Vec::new() };
        let mut v: Vec<_> = entries.map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix)).collect();
        v.sort();
        v
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn game() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(include_str!("../../schema/game.sql")).unwrap();
    conn.execute_batch(
        "INSERT INTO weapons (id, name, rarity, element, weapon_type, max_uncap) VALUES
           ('w1', 'Blade', 'SSR', 'fire', 'sabre', 6), ('w2', 'Axe', 'SR', 'water', 'axe', 4), ('w3', 'Bow', 'R', 'wind', 'bow', 3),
           ('wn', 'Stick', 'N', 'wind', 'staff', 3), ('wb', 'Skill Jewel', 'SR', 'any', 'boost', 3);
         INSERT INTO summons (id, name, rarity, element, max_uncap) VALUES
           ('s1', 'Dragon', 'SSR', 'dark', 6), ('s2', 'Carrier', 'SR', 'light', 1), ('s3', 'Fairy', 'R', 'earth', 3);
         INSERT INTO characters (id, name, title, rarity, element, race, specialty, max_uncap) VALUES
           ('c1', 'Vira', 'Grand', 'SSR', 'dark', 'human,Erune', 'Sabre,Dagger', 6), ('c2', 'Lowain', '', 'SR', 'wind', 'Human', 'Axe', 5),
           ('c3', 'Balurga', 'Flame', 'R', 'fire', 'Draph', 'Axe', 3);",
    ).unwrap();
    conn.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 799)
         INSERT INTO characters (id, name, title, rarity, element, max_uncap)
           SELECT printf('c%04d', i), 'Character ' || i, NULL, CASE i % 3 WHEN 0 THEN 'R' WHEN 1 THEN 'SR' ELSE 'SSR' END, 'fire', 3 + i % 4 FROM n;",
    ).unwrap();
    conn
}

fn items() -> Items {
    Items::load(&game()).unwrap()
}

fn full() -> Progression {
    Progression { uncap: Some(5), transcendence: Some(Transcendence::Stage(3)), level: Some(230), skill_level: Some(SkillLevel::Sp), plus: Some(99) }
}

/// A change that names every field.
fn all(p: Progression) -> Change {
    Change { uncap: Some(p.uncap), transcendence: Some(p.transcendence), level: Some(p.level), skill_level: Some(p.skill_level), plus: Some(p.plus) }
}

/// 1,500 weapons, 300 summons and 700 characters in every state version 1 could hold.
fn populated(dir: &Folder) {
    let conn = dir.raw();
    conn.execute_batch(V1).unwrap();
    conn.execute_batch(
        "BEGIN;
         WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 1499)
         INSERT INTO owned_weapons (weapon_id, uncap, skill_level, plus, awakening, awakening_level, added_at)
           SELECT 'w' || (1 + i % 3), i % 7, 1 + (i * 7) % 20, (i % 5 = 0) * 99, CASE i % 4 WHEN 0 THEN 'Attack' END, CASE i % 4 WHEN 0 THEN 4 END,
                  datetime('2026-01-01', i || ' minutes') FROM n;
         WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 299)
         INSERT INTO owned_summons (summon_id, uncap, plus) SELECT 's' || (1 + i % 3), i % 7, (i % 2) * 9 FROM n;
         WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 699)
         INSERT INTO owned_characters (character_id, uncap, awakening, plus, extras_json)
           SELECT printf('c%04d', i), i % 7, CASE i % 9 WHEN 0 THEN 'Defense' END, i % 3, CASE i % 5 WHEN 0 THEN '{\"rings\":3}' END FROM n;
         INSERT INTO saved_teams (name, team_json) VALUES ('Fire', '{\"a\":1}'), ('光パーティー', '{}');
         PRAGMA user_version = 1;
         COMMIT;",
    ).unwrap();
}

/// What a hand-edited or older file could contain.
fn awkward(dir: &Folder) {
    let conn = dir.raw();
    conn.execute_batch(V1).unwrap();
    conn.execute_batch(
        "INSERT INTO owned_weapons (weapon_id) VALUES ('w1'), ('w1'), ('gone');
         INSERT INTO owned_weapons (weapon_id, uncap, skill_level, plus) VALUES ('w1', 9, -3, 100000), ('w1', 'many', 2.5, 'x');
         INSERT INTO owned_weapons (weapon_id) VALUES ('w1'); DELETE FROM owned_weapons WHERE uid = 6;
         INSERT INTO owned_summons (summon_id) VALUES ('s1'); DELETE FROM owned_summons;
         INSERT INTO owned_characters (character_id, awakening) VALUES ('消えた', '攻撃');
         INSERT INTO saved_teams (name, team_json) VALUES ('光', '{}');
         PRAGMA user_version = 1;",
    ).unwrap();
}

type Table = Vec<Vec<rusqlite::types::Value>>;

/// Every row of every table, to compare files.
fn dump(path: &Path) -> BTreeMap<String, Table> {
    let conn = Connection::open(path).unwrap();
    let mut names = conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").unwrap();
    let names: Vec<String> = names.query_map([], |r| r.get(0)).unwrap().map(|n| n.unwrap()).collect();
    names.into_iter().map(|n| (n.clone(), rows(&conn, &format!("SELECT * FROM {n} ORDER BY 1")))).collect()
}

fn rows(conn: &Connection, sql: &str) -> Table {
    let mut st = conn.prepare(sql).unwrap();
    let width = st.column_count();
    let got = st.query_map([], |r| (0..width).map(|i| r.get(i)).collect()).unwrap();
    got.map(|r| r.unwrap()).collect()
}

fn version_of(path: &Path) -> i64 {
    Connection::open(path).unwrap().pragma_query_value(None, "user_version", |r| r.get(0)).unwrap()
}

// ---- the upgrade ----

#[test]
fn upgrade_keeps_every_copy_and_makes_defaults_unknown() {
    let dir = Folder::new();
    populated(&dir);
    let old = dump(&dir.file());
    let store = dir.open();
    assert_eq!(store.storage(), &Storage { state: State::Ready, reason: None });
    assert_eq!(store.counts().unwrap(), Counts { characters: 700, weapons: 1500, summons: 300 });
    drop(store);

    let conn = dir.raw();
    assert_eq!(rows(&conn, "SELECT uid, weapon_id, awakening, awakening_level, added_at FROM owned_weapons ORDER BY uid"),
        old["owned_weapons"].iter().map(|r| [0, 1, 5, 6, 7].map(|i| r[i].clone()).to_vec()).collect::<Table>());
    assert_eq!(rows(&conn, "SELECT uid, summon_id, added_at FROM owned_summons ORDER BY uid"),
        old["owned_summons"].iter().map(|r| [0, 1, 4].map(|i| r[i].clone()).to_vec()).collect::<Table>());
    assert_eq!(rows(&conn, "SELECT character_id, awakening, extras_json, added_at FROM owned_characters ORDER BY character_id"),
        old["owned_characters"].iter().map(|r| [0, 2, 4, 5].map(|i| r[i].clone()).to_vec()).collect::<Table>());
    assert_eq!(rows(&conn, "SELECT * FROM saved_teams ORDER BY 1"), old["saved_teams"]);

    // The only values that differ are the listed ones.
    let backup = &dir.backups("user-before-v5-")[0];
    conn.execute("ATTACH ?1 AS old", [backup.to_string_lossy()]).unwrap();
    for (table, id) in [("owned_weapons", "uid"), ("owned_summons", "uid"), ("owned_characters", "character_id")] {
        let skill = if table == "owned_weapons" { "OR n.skill_level IS NOT nullif(o.skill_level, 1)" } else { "" };
        let wrong: i64 = conn.query_row(&format!(
            "SELECT COUNT(*) FROM main.{table} n JOIN old.{table} o USING ({id}) WHERE n.source <> 'v1' OR n.level IS NOT NULL OR n.removed_at IS NOT NULL
             OR n.uncap IS NOT CASE o.uncap WHEN 0 THEN NULL WHEN 6 THEN 5 ELSE o.uncap END
             OR n.transcendence IS NOT CASE o.uncap WHEN 6 THEN 'started' END OR n.plus IS NOT nullif(o.plus, 0) {skill}"), [], |r| r.get(0)).unwrap();
        assert_eq!(wrong, 0, "{table}");
    }
    assert_eq!(version_of(backup), 1);
    assert_eq!(dump(backup), old);
}

#[test]
fn upgrade_handles_an_empty_file_and_odd_values() {
    let dir = Folder::new();
    dir.raw().execute_batch(&format!("{V1} PRAGMA user_version = 1;")).unwrap();
    assert_eq!(dir.open().snapshot().unwrap(), Snapshot { revision: 0, copies: vec![] });

    let dir = Folder::new();
    awkward(&dir);
    let mut store = dir.open();
    let copies = store.snapshot().unwrap().copies;
    let weapons: Vec<_> = copies.iter().filter(|c| c.kind == Kind::Weapon).collect();
    assert_eq!(weapons.iter().map(|c| (c.uid, c.item_id.as_str(), c.in_catalog)).collect::<Vec<_>>(),
        [(1, "w1", true), (2, "w1", true), (3, "gone", false), (4, "w1", true), (5, "w1", true)]);
    assert!(weapons.iter().all(|c| c.progression == Progression::default()));
    let c = copies.iter().find(|c| c.kind == Kind::Character).unwrap();
    assert_eq!((c.item_id.as_str(), c.awakening.as_deref()), ("消えた", Some("攻撃")));
    // Numbers of copies deleted before the upgrade are not given out again.
    assert_eq!(store.add(Kind::Weapon, "w1", 4).unwrap().row.uid, 7);
    assert_eq!(store.add(Kind::Summon, "s1", 0).unwrap().row.uid, 2);
}

#[test]
fn upgrade_killed_at_any_step_leaves_version_1() {
    let source = Folder::new();
    awkward(&source);
    let before = dump(&source.file());
    let mut stopped = 0;
    for n in 0.. {
        let dir = Folder::new();
        std::fs::copy(source.file(), dir.file()).unwrap();
        match child(&dir.0, "open", Some(n)) {
            9 => stopped += 1,
            0 => break,
            code => panic!("exit {code} at {n}"),
        }
        assert_eq!(version_of(&dir.file()), 1, "at {n}");
        assert_eq!(dump(&dir.file()), before, "at {n}");
        assert_eq!(dir.open().storage().state, State::Ready, "at {n}");
        assert_eq!(version_of(&dir.file()), 5);
    }
    assert!(stopped > 20, "{stopped}");
}

#[test]
fn upgrade_without_room_or_backup_leaves_version_1() {
    // A file where the backup folder should be.
    let dir = Folder::new();
    awkward(&dir);
    let before = dump(&dir.file());
    std::fs::write(dir.0.join("backups"), "").unwrap();
    assert_eq!(dir.open().storage().state, State::Unavailable);
    assert_eq!((version_of(&dir.file()), dump(&dir.file())), (1, before.clone()));
    std::fs::remove_file(dir.0.join("backups")).unwrap();
    assert_eq!(dir.open().storage().state, State::Ready);

    // A disk that fills up halfway.
    let dir = Folder::new();
    populated(&dir);
    let before = dump(&dir.file());
    let conn = dir.raw();
    let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
    conn.query_row(&format!("PRAGMA max_page_count = {}", pages + 2), [], |r| r.get::<_, i64>(0)).unwrap();
    conn.execute_batch("PRAGMA journal_mode = WAL; BEGIN IMMEDIATE").unwrap();
    let failed = storage::upgrade(&conn, &dir.file(), &dir.0.join("backups")).unwrap_err();
    assert!(matches!(&failed, storage::Refused::Other(reason) if reason == "The disk is full."), "{failed:?}");
    drop(conn);
    assert_eq!((version_of(&dir.file()), dump(&dir.file())), (1, before));
    assert_eq!(dir.open().storage().state, State::Ready);
}

/// Everything the interface does with a copy, with the numbers exactly as it receives them.
#[test]
fn large_numbers_survive_the_trip_through_the_interface() {
    const HIGH: i64 = (1 << 53) + 1;
    let dir = Folder::new();
    awkward(&dir);
    // One copy above what JavaScript holds exactly, and a deleted one above that.
    dir.raw().execute_batch(&format!(
        "INSERT INTO owned_weapons (uid, weapon_id) VALUES ({HIGH}, 'w2'), ({}, 'w3'); DELETE FROM owned_weapons WHERE weapon_id = 'w3';
         INSERT INTO owned_summons (uid, summon_id) VALUES ({HIGH}, 's1'); DELETE FROM owned_summons;", HIGH + 2)).unwrap();
    let mut store = dir.open();
    assert_eq!(store.storage().state, State::Ready);
    let sent = |v: &Value, field| number_from(&v[field], field).unwrap();
    let kept = serde_json::to_value(store.list()).unwrap()["copies"].as_array().unwrap().iter().find(|c| c["item_id"] == "w2").unwrap().clone();
    assert_eq!(kept["uid"], json!("9007199254740993"));

    for (kind, id, uid) in [(Kind::Weapon, "w3", HIGH + 3), (Kind::Summon, "s1", HIGH + 1)] {
        let table = kind.table().0;
        let added = serde_json::to_value(store.add(kind, id, 0).unwrap()).unwrap()["row"].clone();
        assert_eq!(added["uid"], json!(uid.to_string()));
        store.conn.as_ref().unwrap().execute(&format!("UPDATE {table} SET revision = {HIGH} WHERE uid = {uid}"), []).unwrap();
        let change = Change::from_json(&json!({ "uncap": 1 })).unwrap();
        let edited = serde_json::to_value(store.update(kind, sent(&added, "uid"), HIGH, change).unwrap()).unwrap();
        assert_eq!((&edited["uid"], &edited["revision"]), (&added["uid"], &json!((HIGH + 1).to_string())));
        let removed = serde_json::to_value(store.remove(kind, sent(&edited, "uid"), sent(&edited, "revision")).unwrap()).unwrap();
        let previous = serde_json::to_value(store.add(kind, id, 0).unwrap()).unwrap()["previous"].clone();
        assert_eq!(previous["uid"], added["uid"]);
        let back = store.restore(kind, sent(&removed, "uid")).unwrap();
        assert_eq!((back.uid, back.progression.uncap), (uid, Some(1)));
    }

    store.conn.as_ref().unwrap().execute(&format!("UPDATE inventory_state SET revision = {HIGH}"), []).unwrap();
    assert_eq!(serde_json::to_value(store.list()).unwrap()["revision"], json!("9007199254740993"));
    for bad in [json!(5), json!("05"), json!("+5"), json!(" 5"), json!("5.0"), json!(""), json!("9223372036854775808"), json!(null)] {
        assert_eq!(number_from(&bad, "uid"), Err(Error::Invalid { field: "uid" }), "{bad}");
    }

    // The very last number was used once.
    store.conn.as_ref().unwrap().execute("UPDATE sqlite_sequence SET seq = 9223372036854775807 WHERE name = 'owned_weapons'", []).unwrap();
    let before = store.snapshot().unwrap();
    assert!(matches!(store.add(Kind::Weapon, "w3", 2), Err(Error::NotSaved { reason }) if reason.contains("no number left")));
    assert_eq!(store.snapshot().unwrap(), before);
}

#[test]
fn old_values_stay_unverified_until_each_is_confirmed() {
    use Field::*;
    let dir = Folder::new();
    dir.raw().execute_batch(&format!("{V1}
        INSERT INTO owned_weapons (weapon_id, uncap, skill_level, plus) VALUES ('w1', 6, 15, 99), ('w1', 4, 1, 0), ('w1', 0, 1, 0);
        INSERT INTO owned_summons (summon_id, uncap, plus) VALUES ('s1', 5, 9);
        INSERT INTO owned_characters (character_id, uncap, plus) VALUES ('c1', 4, 3);
        PRAGMA user_version = 1;")).unwrap();
    let mut store = dir.open();
    let copies = store.snapshot().unwrap().copies;
    assert_eq!(copies.iter().map(|c| c.unverified.clone()).collect::<Vec<_>>(),
        [vec![Uncap, Plus], vec![Uncap, Transcendence, SkillLevel, Plus], vec![Uncap], vec![], vec![Uncap, Plus]]);
    assert!(copies.iter().all(|c| c.source == "v1"));

    // Confirming the same uncap says nothing about the values that were not shown.
    let change = |v: Value| Change::from_json(&v).unwrap();
    let w = &copies[1];
    let w = store.update(Kind::Weapon, w.uid, w.revision, change(json!({ "uncap": 5 }))).unwrap();
    assert_eq!((&w.progression, &w.unverified, w.source.as_str()), (&copies[1].progression, &vec![Transcendence, SkillLevel, Plus], "v1"));
    // Lowering it alone contradicts the transcendence still stored.
    assert_eq!(store.update(Kind::Weapon, w.uid, w.revision, change(json!({ "uncap": 4 }))).unwrap_err(), Error::Invalid { field: "transcendence" });
    let w = store.update(Kind::Weapon, w.uid, w.revision, change(json!({ "uncap": 4, "transcendence": null }))).unwrap();
    assert_eq!(w.progression, Progression { uncap: Some(4), transcendence: None, ..copies[1].progression });
    assert_eq!(serde_json::to_value(&w).unwrap()["unverified"], json!(["skill_level", "plus"]));

    // Removal, undo, an offer and a restart keep the marks.
    let gone = store.remove(Kind::Weapon, w.uid, w.revision).unwrap();
    let offer = store.add(Kind::Weapon, "w1", 2).unwrap();
    assert_eq!((offer.previous.unwrap().unverified, offer.row.unverified), (vec![SkillLevel, Plus], vec![]));
    store.restore(Kind::Weapon, gone.uid).unwrap();
    drop(store);
    let mut store = dir.open();
    let w = store.snapshot().unwrap().copies.into_iter().find(|c| c.kind == Kind::Weapon && c.uid == w.uid).unwrap();
    assert_eq!(w.unverified, [SkillLevel, Plus]);
    let w = store.update(Kind::Weapon, w.uid, w.revision, change(json!({ "skill_level": 15, "plus": null }))).unwrap();
    assert_eq!((w.progression.plus, w.unverified), (None, vec![]));
}

#[test]
fn a_level_from_another_uncap_is_kept_but_not_confirmed() {
    let dir = Folder::new();
    let mut store = dir.open();
    let row = store.add(Kind::Weapon, "w1", 0).unwrap().row;
    let mut save = |c: &Copy, v: Value| store.update(Kind::Weapon, c.uid, c.revision, Change::from_json(&v).unwrap()).unwrap();
    let row = save(&row, json!({ "uncap": 5, "transcendence": "none", "level": 200, "skill_level": 20, "plus": 99 }));
    assert!(row.unverified.is_empty());
    let same = save(&row, json!({ "uncap": 5, "transcendence": "none" }));
    assert!(same.unverified.is_empty());
    let lower = save(&same, json!({ "uncap": 3, "transcendence": null }));
    assert_eq!((lower.progression.level, &lower.unverified), (Some(200), &vec![Field::Level, Field::SkillLevel]));
    let seen = save(&lower, json!({ "level": 100, "skill_level": 10 }));
    assert!(seen.unverified.is_empty());
    let both = save(&seen, json!({ "uncap": 4, "level": 150 }));
    assert_eq!(both.unverified, [Field::SkillLevel]);
    // Not transcended at 4 stars is not the same as not transcended at 5.
    let four = save(&both, json!({ "transcendence": "none", "level": null, "skill_level": null }));
    let five = save(&four, json!({ "uncap": 5 }));
    assert_eq!((five.progression.transcendence, five.unverified), (Some(Transcendence::None), vec![Field::Transcendence]));
}

fn add_reviewed_item(store: &mut Store, id: &str, series: &str, max_uncap: i64) {
    let kind = Kind::Weapon;
    let mut item = store.items.find(kind, "w1").unwrap().clone();
    item.id = id.into();
    item.series = Some(series.into());
    item.max_uncap = max_uncap;
    store.items.index.insert((kind, id.into()), store.items.list.len());
    store.items.list.push(item);
}

#[test]
fn manual_skill_level_policy_uses_the_final_observed_stage() {
    let mut store = Store::temporary(items()).unwrap();
    let kind = Kind::Weapon;
    let ordinary = "1040401500";
    let opus = "1040310700";
    let sp = "1040206900";
    let lyre = "1040802300";
    let celestial = "1040517100";
    for (id, series, max) in [(ordinary, "omega", 5), (opus, "dark opus", 6), (sp, "beast", 3),
                             (lyre, "beast", 3), (celestial, "celestial", 5)] {
        add_reviewed_item(&mut store, id, series, max);
    }
    let edit = |store: &mut Store, copy: &Copy, value: Value| {
        store.edit(kind, copy.uid, copy.revision, Change::from_json(&value).unwrap())
    };
    let rejected = |store: &mut Store, copy: &Copy, value: Value| {
        let before = store.snapshot().unwrap();
        assert_eq!(edit(store, copy, value), Err(Error::Invalid { field: "skill_level" }));
        assert_eq!(store.snapshot().unwrap(), before);
    };
    let blank = store.add(kind, ordinary, 0).unwrap().row;
    assert_eq!(blank.skill_level_policy, Some(SkillLevelPolicy::Unknown { reason: SkillLevelUnknown::StageNotConfirmed }));
    rejected(&mut store, &blank, json!({"skill_level": 10}));
    rejected(&mut store, &blank, json!({"uncap": 3, "skill_level": 11}));
    let three = edit(&mut store, &blank, json!({"uncap": 3, "skill_level": 10})).unwrap();
    rejected(&mut store, &three, json!({"skill_level": 16}));
    rejected(&mut store, &three, json!({"uncap": 4, "skill_level": 16}));
    rejected(&mut store, &three, json!({"skill_level": "sp"}));
    let four = edit(&mut store, &three, json!({"uncap": 4, "skill_level": 15})).unwrap();
    assert_eq!(serde_json::to_value(&four).unwrap()["skill_level_policy"], json!({"kind":"numeric","min":1,"max":15}));
    let carried = edit(&mut store, &four, json!({"uncap": 3})).unwrap();
    assert_eq!(carried.progression.skill_level, Some(SkillLevel::Level(15)));
    assert!(carried.unverified.contains(&Field::SkillLevel));
    rejected(&mut store, &carried, json!({"skill_level": 15}));

    let blank = store.add(kind, opus, 0).unwrap().row;
    rejected(&mut store, &blank, json!({"uncap": 5, "skill_level": 20}));
    rejected(&mut store, &blank, json!({"uncap": 5, "transcendence": "none", "skill_level": 21}));
    let five = edit(&mut store, &blank, json!({"uncap": 5, "transcendence": "none", "skill_level": 20})).unwrap();
    let mid = edit(&mut store, &five, json!({"uncap": 5, "transcendence": 3})).unwrap();
    assert_eq!(mid.skill_level_policy, Some(SkillLevelPolicy::Unknown { reason: SkillLevelUnknown::StageNotReviewed }));
    rejected(&mut store, &mid, json!({"uncap": 5, "transcendence": 5, "skill_level": 26}));
    let final_stage = edit(&mut store, &mid, json!({"uncap": 5, "transcendence": 5, "skill_level": 25})).unwrap();
    assert_eq!(final_stage.skill_level_policy, Some(SkillLevelPolicy::Numeric { min: 1, max: 25 }));
    assert_eq!(final_stage.progression.skill_level, Some(SkillLevel::Level(25)));
    assert!(!final_stage.unverified.contains(&Field::SkillLevel));

    for id in [sp, lyre] {
        let blank = store.add(kind, id, 0).unwrap().row;
        assert_eq!(blank.skill_level_policy, Some(SkillLevelPolicy::Sp));
        rejected(&mut store, &blank, json!({"skill_level": 1}));
        let observed = edit(&mut store, &blank, json!({"skill_level": "sp"})).unwrap();
        assert_eq!(observed.progression.skill_level, Some(SkillLevel::Sp));
    }

    let blank = store.add(kind, celestial, 0).unwrap().row;
    assert_eq!(blank.skill_level_policy, Some(SkillLevelPolicy::Unknown { reason: SkillLevelUnknown::ItemNotReviewed }));
    rejected(&mut store, &blank, json!({"uncap": 5, "skill_level": 20}));
    // The trusted observation path can still preserve a recorded value outside the manual policy.
    let old = store.update(kind, blank.uid, blank.revision, Change::from_json(&json!({"skill_level": "sp"})).unwrap()).unwrap();
    rejected(&mut store, &old, json!({"skill_level": 20}));
    let saved = edit(&mut store, &old, json!({"skill_level": "sp", "plus": 7})).unwrap();
    assert_eq!((saved.progression.skill_level, saved.progression.plus), (Some(SkillLevel::Sp), Some(7)));
    let clear = edit(&mut store, &saved, json!({"skill_level": null})).unwrap();
    assert_eq!(clear.progression.skill_level, None);
}

/// The first review build wrote version 2, where one edit marked every value of the row as manual.
#[test]
fn a_version_2_file_is_upgraded_too() {
    let dir = Folder::new();
    dir.raw().execute_batch(&format!("{V1} INSERT INTO owned_weapons (weapon_id, uncap, skill_level) VALUES ('w1', 3, 9), ('w1', 4, 9);
        BEGIN; {} COMMIT; PRAGMA user_version = 2;
        UPDATE owned_weapons SET source = 'manual', revision = 2 WHERE uid = 1; UPDATE owned_weapons SET removed_at = '2026-12-22' WHERE uid = 2;
        INSERT INTO owned_weapons (weapon_id, item_name, uncap, level, source) VALUES ('w1', 'Blade', 4, 150, 'manual'); UPDATE inventory_state SET revision = 37;",
        include_str!("../../schema/user_v2.sql"))).unwrap();
    let before = dump(&dir.file());
    let mut store = dir.open();
    let seen = store.snapshot().unwrap();
    assert_eq!((seen.revision, seen.copies.len()), (37, 2));
    assert_eq!(seen.copies.iter().map(|c| (c.source.as_str(), c.unverified.clone())).collect::<Vec<_>>(),
        [("v1", vec![Field::Uncap, Field::SkillLevel]), ("manual", vec![])]);
    assert_eq!(store.restore(Kind::Weapon, 2).unwrap().unverified, [Field::Uncap, Field::SkillLevel]);
    let backup = &dir.backups("user-before-v5-")[0];
    assert_eq!((version_of(backup), dump(backup)), (2, before));
}

#[test]
fn windows_starting_together_upgrade_once() {
    for _ in 0..5 {
        let dir = Folder::new();
        populated(&dir);
        let starts: Vec<_> = (0..4).map(|_| command(&dir.0, "open").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()).collect();
        for mut c in starts {
            assert!(c.wait().unwrap().success());
        }
        assert_eq!(dir.backups("user-before-v5-").len(), 1);
        assert_eq!(dir.open().counts().unwrap().weapons, 1500);
    }
}

#[test]
fn going_back_to_the_backup_works() {
    let dir = Folder::new();
    populated(&dir);
    let before = dump(&dir.file());
    let mut store = dir.open();
    store.add(Kind::Character, "c1", 0).unwrap();
    drop(store);
    let backup = dir.backups("user-before-v5-").remove(0);
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.0.join(format!("{USER_FILE}{end}")));
    }
    std::fs::copy(&backup, dir.file()).unwrap();
    assert_eq!(dump(&dir.file()), before);
    assert_eq!(dir.open().counts().unwrap().characters, 700);
}

// ---- files that cannot be used ----

#[test]
fn unusable_files_are_left_alone() {
    let newer = Folder::new();
    newer.raw().execute_batch("CREATE TABLE future (x); INSERT INTO future VALUES (1); PRAGMA user_version = 6;").unwrap();
    let other = Folder::new();
    other.raw().execute_batch("CREATE TABLE notes (x);").unwrap();
    let garbage = Folder::new();
    std::fs::write(garbage.file(), "not a database, whatever its name says".repeat(100)).unwrap();
    let damaged = Folder::new();
    populated(&damaged);
    let mut bytes = std::fs::read(damaged.file()).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle..middle + 8192].fill(0xA5);
    std::fs::write(damaged.file(), bytes).unwrap();

    for (dir, state) in [(newer, State::NewerDatabase), (other, State::Unavailable), (garbage, State::Unavailable), (damaged, State::Unavailable)] {
        let before = std::fs::read(dir.file()).unwrap();
        let mut store = dir.open();
        assert_eq!(store.storage().state, state);
        assert_eq!(store.counts(), None);
        let list = serde_json::to_value(store.list()).unwrap();
        assert_eq!((&list["copies"], &list["revision"]), (&json!(null), &json!(null)));
        let refused = store.add(Kind::Weapon, "w1", 0).unwrap_err();
        assert!(matches!((state, refused), (State::NewerDatabase, Error::NewerDatabase) | (State::Unavailable, Error::StorageUnavailable { .. })));
        drop(store);
        assert!(std::fs::read(dir.file()).unwrap() == before, "the file changed");
        assert!(dir.backups("").is_empty());
    }
}

#[test]
fn a_locked_or_read_only_file_is_not_replaced() {
    let dir = Folder::new();
    awkward(&dir);
    let before = dump(&dir.file());
    let mut rights = std::fs::metadata(dir.file()).unwrap().permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(dir.file(), rights.clone()).unwrap();
    assert_eq!(dir.open().storage().reason.as_deref(), Some("SIERO isn't allowed to write to its data folder."));
    #[allow(clippy::permissions_set_readonly_false)]
    rights.set_readonly(false);
    std::fs::set_permissions(dir.file(), rights).unwrap();
    assert_eq!(dump(&dir.file()), before);

    let holder = dir.raw();
    holder.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert_eq!(dir.open().storage().reason.as_deref(), Some("Another program is using the file."));
    holder.execute_batch("ROLLBACK").unwrap();
    drop(holder);
    assert_eq!(dir.open().storage().state, State::Ready);
}

// ---- edits ----

#[test]
fn register_edit_remove_and_undo_every_kind_and_rarity() {
    let dir = Folder::new();
    let mut store = dir.open();
    for (kind, ids) in [(Kind::Weapon, ["w1", "w2", "w3"]), (Kind::Summon, ["s1", "s2", "s3"]), (Kind::Character, ["c1", "c2", "c3"])] {
        for id in ids {
            let added = store.add(kind, id, 0).unwrap();
            assert_eq!((added.row.progression, added.previous), (Progression::default(), None));
            assert!(added.row.item_name.is_some() && added.row.source == "manual");
            let skill_level = (kind == Kind::Weapon).then_some(SkillLevel::Level(10));
            let to = Progression { uncap: Some(1), transcendence: Some(Transcendence::None), level: Some(40), skill_level, plus: Some(0) };
            let edited = store.update(kind, added.row.uid, added.row.revision, all(to)).unwrap();
            assert_eq!((edited.progression, edited.uid), (to, added.row.uid));
            let removed = store.remove(kind, edited.uid, edited.revision).unwrap();
            assert!(store.snapshot().unwrap().copies.iter().all(|c| (c.kind, c.uid) != (kind, removed.uid)));
            // Undo survives a restart and brings back the same copy.
            store = dir.open();
            let back = store.restore(kind, removed.uid).unwrap();
            assert_eq!((back.uid, back.progression, back.revision), (edited.uid, to, removed.revision + 1));
        }
    }
    assert_eq!(store.snapshot().unwrap().revision, 9 * 4);
    assert_eq!(store.counts().unwrap(), Counts { characters: 3, weapons: 3, summons: 3 });
}

#[test]
fn unknown_is_never_zero() {
    let dir = Folder::new();
    let mut store = dir.open();
    let row = store.add(Kind::Weapon, "w1", 0).unwrap().row;
    let unknown = json!({ "uncap": null, "transcendence": null, "level": null, "skill_level": null, "plus": null });
    assert_eq!(serde_json::to_value(&row).unwrap()["progression"], unknown);
    // Each field alone known, then unknown again, through a restart each time.
    let known = json!({ "uncap": 0, "transcendence": "none", "level": 1, "skill_level": "sp", "plus": 0 });
    let mut revision = row.revision;
    for field in ["uncap", "transcendence", "level", "skill_level", "plus"] {
        for value in [&known[field], &json!(null)] {
            let mut to = unknown.clone();
            to[field] = value.clone();
            revision = store.update(Kind::Weapon, row.uid, revision, Change::from_json(&to).unwrap()).unwrap().revision;
            store = dir.open();
            let list = serde_json::to_value(store.list()).unwrap();
            assert_eq!(list["copies"][0]["progression"], to);
        }
    }
    let to = full();
    store.update(Kind::Weapon, row.uid, revision, all(to)).unwrap();
    let json = serde_json::to_value(dir.open().list()).unwrap()["copies"][0]["progression"].clone();
    assert_eq!(json, json!({ "uncap": 5, "transcendence": 3, "level": 230, "skill_level": "sp", "plus": 99 }));
    assert_eq!(Change::from_json(&json).unwrap(), all(to));
}

#[test]
fn copies_are_independent() {
    let dir = Folder::new();
    let mut store = dir.open();
    for (kind, id, table) in [(Kind::Weapon, "w1", "owned_weapons"), (Kind::Summon, "s1", "owned_summons")] {
        let copies: Vec<_> = (0..3).map(|n| store.add(kind, id, n).unwrap().row).collect();
        let others = format!("SELECT * FROM {table} WHERE uid <> {} ORDER BY uid", copies[1].uid);
        let before = rows(&dir.raw(), &others);
        let to = Progression { skill_level: None, ..full() };
        let edited = store.update(kind, copies[1].uid, copies[1].revision, all(to)).unwrap();
        store.remove(kind, edited.uid, edited.revision).unwrap();
        assert_eq!(rows(&dir.raw(), &others), before);
        // A new copy gets a new number. The removed values are offered, not applied.
        let again = store.add(kind, id, 2).unwrap();
        assert_eq!((again.row.uid, again.row.progression), (copies[2].uid + 1, Progression::default()));
        assert_eq!(again.previous.map(|p| (p.uid, p.progression)), Some((edited.uid, to)));
    }
}

#[test]
fn duplicates_and_stale_edits_change_nothing() {
    let dir = Folder::new();
    let (mut one, mut two) = (dir.open(), dir.open());
    let w = one.add(Kind::Weapon, "w1", 0).unwrap().row;
    let c = one.add(Kind::Character, "c1", 0).unwrap().row;
    let revision = one.snapshot().unwrap().revision;

    // The same click twice, and a second window that has not seen the first.
    assert_eq!(two.add(Kind::Weapon, "w1", 0).unwrap_err(), Error::Changed { rows: vec![w.clone()] });
    assert_eq!(two.add(Kind::Character, "c1", 0).unwrap_err(), Error::Changed { rows: vec![c.clone()] });
    assert_eq!(two.add(Kind::Character, "c1", 1).unwrap_err(), Error::AlreadyOwned);
    dir.raw().execute("INSERT INTO owned_characters (character_id, source) VALUES ('c1', 'manual')", []).unwrap_err();
    assert_eq!(two.restore(Kind::Weapon, w.uid).unwrap_err(), Error::Changed { rows: vec![w.clone()] });
    assert_eq!(two.restore(Kind::Weapon, 99).unwrap_err(), Error::Changed { rows: vec![] });
    assert_eq!(one.snapshot().unwrap().revision, revision);

    let edited = one.update(Kind::Weapon, w.uid, w.revision, all(full())).unwrap();
    assert_eq!(two.update(Kind::Weapon, w.uid, w.revision, all(Progression::default())).unwrap_err(), Error::Changed { rows: vec![edited.clone()] });
    assert_eq!(two.remove(Kind::Weapon, w.uid, w.revision).unwrap_err(), Error::Changed { rows: vec![edited] });

    // Registered again after a removal: undo would make two.
    one.remove(Kind::Character, c.uid, c.revision).unwrap();
    let again = one.add(Kind::Character, "c1", 0).unwrap().row;
    assert_eq!(one.restore(Kind::Character, c.uid).unwrap_err(), Error::AlreadyOwned);
    one.remove(Kind::Character, again.uid, again.revision).unwrap();
    assert_eq!(one.restore(Kind::Character, c.uid).unwrap().uid, c.uid);
}

#[test]
fn invalid_input_is_refused_with_its_field() {
    let dir = Folder::new();
    let mut store = dir.open();
    assert_eq!(store.add(Kind::Weapon, "nope", 0).unwrap_err(), Error::NotInCatalog);
    assert_eq!(store.add(Kind::Summon, "w1", 0).unwrap_err(), Error::NotInCatalog);
    assert_eq!(store.add(Kind::Weapon, "wn", 0).unwrap_err(), Error::NotRegisterable);
    assert_eq!(store.add(Kind::Weapon, "wb", 0).unwrap_err(), Error::NotRegisterable);
    assert_eq!(Kind::parse("item"), Err(Error::Invalid { field: "kind" }));
    let mut rows = BTreeMap::new();
    for (kind, id) in [(Kind::Weapon, "w1"), (Kind::Weapon, "w2"), (Kind::Summon, "s1"), (Kind::Summon, "s2"), (Kind::Character, "c2")] {
        rows.insert(id, store.add(kind, id, 0).unwrap().row);
    }
    let before = dump(&dir.file());
    for (id, change, field) in [
        ("w1", json!({ "uncap": 6 }), "uncap"), ("w1", json!({ "uncap": -1 }), "uncap"), ("w1", json!({ "uncap": "4" }), "uncap"),
        ("w1", json!({ "uncap": 4.5 }), "uncap"), ("w2", json!({ "uncap": 5 }), "uncap"), ("s2", json!({ "uncap": 2 }), "uncap"),
        ("w1", json!({ "uncap": 5, "transcendence": 0 }), "transcendence"), ("w1", json!({ "uncap": 5, "transcendence": 6 }), "transcendence"),
        ("w1", json!({ "uncap": 5, "transcendence": "3" }), "transcendence"), ("w1", json!({ "uncap": 4, "transcendence": 1 }), "transcendence"),
        ("w1", json!({ "transcendence": "started" }), "transcendence"), ("c2", json!({ "uncap": 5, "transcendence": "started" }), "transcendence"),
        ("w1", json!({ "level": 0 }), "level"), ("w1", json!({ "level": 301 }), "level"), ("w1", json!({ "level": 1e30 }), "level"),
        ("w1", json!({ "skill_level": 0 }), "skill_level"), ("w1", json!({ "skill_level": "SP" }), "skill_level"),
        ("s1", json!({ "skill_level": 10 }), "skill_level"), ("c2", json!({ "skill_level": "sp" }), "skill_level"),
        ("w1", json!({ "plus": -1 }), "plus"), ("w1", json!({ "plus": 1000 }), "plus"),
    ] {
        let mut to = json!({ "uncap": null, "transcendence": null, "level": null, "skill_level": null, "plus": null });
        for (k, v) in change.as_object().unwrap() {
            to[k] = v.clone();
        }
        let row = &rows[id];
        let got = Change::from_json(&to).and_then(|c| store.update(row.kind, row.uid, row.revision, c));
        assert_eq!(got.unwrap_err(), Error::Invalid { field }, "{id} {change}");
    }
    for bad in [json!({}), json!(null), json!([1]), json!({ "uncaps": 3 }), json!({ "uncap": 3, "awakening": "x" })] {
        assert_eq!(Change::from_json(&bad).unwrap_err(), Error::Invalid { field: "changes" });
    }
    for alone in [json!({ "transcendence": 2 }), json!({ "transcendence": "started" })] {
        assert_eq!(Change::from_json(&alone).unwrap_err(), Error::Invalid { field: "transcendence" });
    }
    assert_eq!(dump(&dir.file()), before);
    // The database refuses contradictions on its own.
    for bad in ["uncap = 6", "uncap = -1", "transcendence = '2'", "uncap = 4, transcendence = '2'", "uncap = 5, transcendence = '9'",
        "skill_sp = 1, skill_level = 15", "level = 'high'", "plus = -1", "source = 'guess'"] {
        dir.raw().execute(&format!("UPDATE owned_weapons SET {bad} WHERE uid = 1"), []).unwrap_err();
    }
}

#[test]
fn a_catalog_that_drops_an_item_keeps_the_copy() {
    let dir = Folder::new();
    let mut store = dir.open();
    let w = store.add(Kind::Weapon, "w1", 0).unwrap().row;
    let w = store.update(Kind::Weapon, w.uid, w.revision, all(full())).unwrap();
    drop(store);

    let without = game();
    without.execute("DELETE FROM weapons WHERE id = 'w1'", []).unwrap();
    let mut store = Store::open(&dir.0, Items::load(&without).unwrap());
    let seen = store.snapshot().unwrap().copies.remove(0);
    assert_eq!(seen, Copy { in_catalog: false, ..w.clone() });
    assert_eq!(seen.item_name.as_deref(), Some("Blade"));
    assert_eq!(store.update(Kind::Weapon, w.uid, w.revision, all(Progression::default())).unwrap_err(), Error::NotInCatalog);
    let gone = store.remove(Kind::Weapon, w.uid, w.revision).unwrap();
    store.restore(Kind::Weapon, gone.uid).unwrap();
    drop(store);
    assert_eq!(dir.open().snapshot().unwrap().copies[0].progression, full());
}

#[test]
fn catalog_is_ordered_and_split() {
    let items = items();
    let names: Vec<_> = items.list.iter().filter(|i| i.kind != Kind::Character).map(|i| i.id.as_str()).collect();
    assert_eq!(names, ["w1", "w2", "w3", "s1", "s2", "s3"]);
    let vira = items.find(Kind::Character, "c1").unwrap();
    assert_eq!((vira.race.join("/"), vira.specialty.join("/")), ("Human/Erune".into(), "Sabre/Dagger".into()));
    assert_eq!(items.find(Kind::Character, "c2").unwrap().title, None);
}

#[test]
fn modifiers_keep_none_and_unknown_apart() {
    let game = game();
    game.execute_batch(
        "INSERT INTO weapons (id, name, rarity, element, weapon_type, max_uncap)
           SELECT 'm' || value, 'M', 'SSR', 'fire', 'sabre', 4 FROM json_each('[1,2,3,4,5,6,7,8]');
         INSERT INTO weapon_skills (weapon_id, slot, unlock_level, name, icon) VALUES
           ('m1', 1, 0, 'Might', 'ws_skill_atk_1_2.png'), ('m1', 2, 0, 'Unread EX', 'Ws skill hp a 1 1.png'),
           ('m2', 1, 0, 'Echo', 'ws_skill_job_weapon.png'), ('m2', 2, 0, 'Chosen skill', 'ws_skill_blank.png'),
           ('m8', 1, 0, 'Choices missing', 'ws_skill_blank.png'),
           ('m3', 1, 0, 'Unread', 'ws_skill_atk_1_2.png'),
           ('m4', 1, 0, 'Fallback', 'ws_skill_job_weapon.png'), ('m5', 1, 0, 'By type', 'ws_skill_weapon_hp_1.png'),
           ('m6', 1, 0, 'Taboo', 'ws_skill_atk_k_6_3.png'), ('m6', 2, 0, 'Unread', NULL);
         INSERT INTO weapon_skill_options (weapon_id, ix, key, upgrade, name, icon) VALUES
           ('m2', 2, 'a1', 0, 'Omega', 'ws_skill_whole_m_1_3.png'), ('m2', 2, 'a2', 0, 'Normal', 'ws_skill_whole_1_3.png');
         INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json) VALUES
           ('weapon_skill', 'm1:1:0', 'atk', 'normal', '[]'), ('weapon_skill', 'm2:1:0', 'echo', 'other', '[]'),
           ('weapon_skill', 'm4:1:0', 'atk', 'normal', '[]'), ('weapon_skill', 'm5:1:0', 'hp', 'normal', '[]'),
           ('weapon_option', 'm2:2:a1:0', 'atk', 'omega', '[]'), ('weapon_option', 'm2:2:a2:0', 'atk', 'normal', '[]');",
    ).unwrap();
    let items = Items::load(&game).unwrap();
    let of = |id| serde_json::to_value(&items.find(Kind::Weapon, id).unwrap().modifiers).unwrap();
    let is = |has: &[&str], can_have: &[&str], complete| json!({ "has": has, "can_have": can_have, "complete": complete });
    assert_eq!(of("m1"), is(&["normal", "ex"], &[], true), "an icon is enough for EX, also when the skill isn't read");
    assert_eq!(of("m2"), is(&[], &["normal", "omega"], true), "no modifier of its own, and choices kept apart");
    for id in ["m3", "m4", "m5", "m7", "m8"] {
        assert_eq!(of(id), is(&[], &[], false), "{id} is unknown, not without modifiers");
    }
    assert_eq!(of("m6"), is(&["odious"], &[], false), "one known group doesn't make the rest known");
    assert_eq!(items.find(Kind::Summon, "s1").unwrap().modifiers, None);
}

// ---- failures while running ----

#[test]
fn an_edit_killed_at_any_step_is_all_or_nothing() {
    let source = Folder::new();
    let mut store = source.open();
    let a = store.add(Kind::Weapon, "w1", 0).unwrap().row;
    let b = store.add(Kind::Weapon, "w2", 0).unwrap().row;
    store.update(Kind::Weapon, a.uid, a.revision, all(full())).unwrap();
    store.remove(Kind::Weapon, b.uid, b.revision).unwrap();
    drop(store);
    let before = source.open().snapshot().unwrap();
    for what in ["add", "update", "remove", "restore"] {
        let mut stopped = 0;
        for n in 0.. {
            let dir = Folder::new();
            std::fs::copy(source.file(), dir.file()).unwrap();
            let code = child(&dir.0, what, Some(n));
            let after = dir.open().snapshot().unwrap();
            if code == 0 {
                assert_eq!(after.revision, before.revision + 1, "{what}");
                break;
            }
            assert_eq!(code, 9, "{what} at {n}");
            assert_eq!(after, before, "{what} at {n}");
            stopped += 1;
        }
        assert_eq!(stopped, 3, "{what}");
    }
}

#[test]
fn a_reported_save_survives_a_kill() {
    use std::io::{BufRead, BufReader};
    let dir = Folder::new();
    let mut c = command(&dir.0, "add_and_wait").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let saved = BufReader::new(c.stdout.take().unwrap()).lines().any(|l| l.unwrap().contains("saved"));
    c.kill().unwrap();
    c.wait().unwrap();
    assert!(saved);
    assert_eq!(dir.open().snapshot().unwrap().copies.len(), 1);
}

#[test]
fn a_failed_save_changes_nothing_and_can_be_retried() {
    let dir = Folder::new();
    let mut store = dir.open();
    let row = store.add(Kind::Weapon, "w1", 0).unwrap().row;
    let before = store.snapshot().unwrap();

    // Another program holds the file.
    store.conn.as_ref().unwrap().busy_timeout(std::time::Duration::from_millis(50)).unwrap();
    let holder = dir.raw();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(matches!(store.update(Kind::Weapon, row.uid, row.revision, all(full())), Err(Error::NotSaved { .. })));
    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(store.snapshot().unwrap(), before);

    // No room left on the disk.
    let conn = store.conn.as_ref().unwrap();
    let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
    conn.query_row(&format!("PRAGMA max_page_count = {pages}"), [], |r| r.get::<_, i64>(0)).unwrap();
    let mut n = 1;
    let full_disk = loop {
        match store.add(Kind::Weapon, "w1", n) {
            Ok(_) => n += 1,
            Err(e) => break e,
        }
    };
    assert!(matches!(&full_disk, Error::NotSaved { reason } if reason == "The disk is full."), "{full_disk:?}");
    assert_eq!(store.counts().unwrap().weapons, n);
    store.conn.as_ref().unwrap().query_row("PRAGMA max_page_count = 100000", [], |r| r.get::<_, i64>(0)).unwrap();
    store.add(Kind::Weapon, "w1", n).unwrap();
    store.update(Kind::Weapon, row.uid, row.revision, all(full())).unwrap();
}

#[test]
fn an_edit_needs_the_session_backup() {
    let dir = Folder::new();
    let mut store = dir.open();
    let blocked = dir.0.join("backups");
    std::fs::write(&blocked, "").unwrap();
    for _ in 0..2 {
        assert!(matches!(store.add(Kind::Weapon, "w1", 0), Err(Error::NotSaved { reason }) if reason.starts_with("The backup failed. SIERO")));
        assert!(store.snapshot().unwrap().copies.is_empty());
    }
    std::fs::remove_file(&blocked).unwrap();
    store.add(Kind::Weapon, "w1", 0).unwrap();
    store.add(Kind::Weapon, "w1", 1).unwrap();
    assert_eq!(dir.backups("user-edit-").len(), 1);
    drop(store);

    // One per session, the newest five kept, each holding what was there before its first edit.
    for n in 2..8 {
        dir.open().add(Kind::Weapon, "w1", n).unwrap();
    }
    let kept = dir.backups("user-edit-");
    assert_eq!(kept.iter().map(|p| dump(p)["owned_weapons"].len()).collect::<Vec<_>>(), [3, 4, 5, 6, 7]);
    assert!(dir.backups("").iter().all(|p| !p.to_string_lossy().ends_with(".part")));
}

#[test]
fn a_temporary_inventory_writes_no_file() {
    let mut store = Store::temporary(items()).unwrap();
    assert_eq!(store.storage().state, State::Temporary);
    store.add(Kind::Weapon, "w1", 0).unwrap();
    assert_eq!(store.snapshot().unwrap().copies.len(), 1);
}

#[test]
fn errors_reach_the_interface_as_codes() {
    let text = |e: Error| serde_json::to_value(e).unwrap();
    assert_eq!(text(Error::NotInCatalog), json!({ "code": "not_in_catalog" }));
    assert_eq!(text(Error::Invalid { field: "level" }), json!({ "code": "invalid", "field": "level" }));
    assert_eq!(text(Error::Changed { rows: vec![] }), json!({ "code": "changed", "rows": [] }));
    assert_eq!(text(Error::NotSaved { reason: "x".into() }), json!({ "code": "not_saved", "reason": "x" }));
}

/// `SIERO_PACK` is the path of a real catalog. It is only read.
#[test]
#[ignore = "needs a game pack in SIERO_PACK"]
fn real_catalog_registers_every_item() {
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let game = Connection::open_with_flags(std::env::var_os("SIERO_PACK").unwrap(), flags).unwrap();
    let count = |sql: &str| game.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    let mut store = Store::temporary(Items::load(&game).unwrap()).unwrap();
    let list: Vec<_> = store.catalog().iter().map(|i| (i.kind, i.id.clone())).collect();
    let expected = count("SELECT (SELECT COUNT(*) FROM characters WHERE rarity <> 'N') + (SELECT COUNT(*) FROM summons WHERE rarity <> 'N')
        + (SELECT COUNT(*) FROM weapons WHERE rarity <> 'N' AND weapon_type <> 'boost')");
    assert_eq!(list.len() as i64, expected);
    for (kind, id) in &list {
        assert_eq!(&store.add(*kind, id, 0).unwrap().row.item_id, id);
    }
    // A number that only names a picture is not an item.
    let aliases: String = game.query_row("SELECT value FROM meta WHERE key = 'art_aliases'", [], |r| r.get(0)).unwrap();
    let aliases: Value = serde_json::from_str(&aliases).unwrap();
    for picture in aliases["weapons"].as_object().unwrap().values() {
        assert_eq!(store.add(Kind::Weapon, picture.as_str().unwrap(), 0).unwrap_err(), Error::NotInCatalog);
    }
    // Every weapon has the field, and an unknown one says so.
    assert!(store.catalog().iter().all(|i| i.modifiers.is_some() == (i.kind == Kind::Weapon)));
    println!("{} items registered, {} picture numbers refused", list.len(), aliases["weapons"].as_object().unwrap().len());
}
