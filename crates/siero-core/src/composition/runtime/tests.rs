use super::*;
use crate::inventory::{Change, Items, Store, USER_FILE};
use Blocker::*;
use Disposition::*;
use Observation::*;
use serde_json::json;

fn game() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../../../schema/game.sql")).unwrap();
    db.execute_batch("
        INSERT INTO meta VALUES ('schema_version','8'),('built_at','fixture');
        INSERT INTO characters(id,name,rarity,element) VALUES ('c','Actor','SSR','water');
        INSERT INTO weapons(id,name,rarity,element,weapon_type,max_uncap) VALUES
            ('w','Blade','SSR','fire','sabre',6), ('k','Keys','SSR','any','sabre',5);
        INSERT INTO weapon_skill_options(weapon_id,ix,key,name) VALUES
            ('k',2,'b','Second'), ('k',1,'a','First'), ('k',1,'b','Other');
        INSERT INTO summons(id,name,rarity,element,max_uncap) VALUES ('s','Stone','SSR','earth',5);
    ").unwrap();
    db
}

fn setup() -> (Store, RuntimeCatalog) {
    let db = game();
    (Store::temporary(Items::load(&db).unwrap()).unwrap(), RuntimeCatalog::load(&db).unwrap())
}

fn edit(store: &mut Store, row: &Owned, changes: serde_json::Value) {
    store.update(row.kind, row.uid, row.revision, Change::from_json(&changes).unwrap()).unwrap();
}

#[test]
fn empty_and_ownership_only_are_read_only_and_never_p4_confirmations() {
    let (mut store, catalog) = setup();
    let empty = catalog.resolve(&store.snapshot().unwrap());
    assert!(empty.candidates.is_empty());
    for (kind, id) in [(Kind::Weapon, "w"), (Kind::Summon, "s"), (Kind::Character, "c")] {
        store.add(kind, id, 0).unwrap();
    }
    let snapshot = store.snapshot().unwrap();
    let result = catalog.resolve(&snapshot);
    assert_eq!(result.catalog_built_at, "fixture");
    assert_eq!(result.revision, empty.revision + 3);
    assert_eq!(result.candidates.len(), 3);
    for c in &result.candidates {
        // Physical identity is scoped to kind. None of these has a confirmed profile.
        assert_eq!(c.disposition, PendingRules { uid: 1 });
        assert_eq!(c.observations.uncap, Absent);
        assert_eq!(c.observations.transcendence, Absent);
        assert_eq!(c.observations.level, Absent);
        assert_eq!(c.observations.skill_level, Absent);
        assert_eq!(c.observations.plus, Absent);
    }
    assert!(serde_json::from_value::<crate::composition::Confirmed>(serde_json::to_value(&snapshot).unwrap()).is_err());
    assert_eq!(store.snapshot().unwrap(), snapshot);
    let mut permuted = snapshot;
    permuted.copies.reverse();
    assert_eq!(catalog.resolve(&permuted), result);
}

#[test]
fn populated_copy_still_needs_rules_and_a_compatible_pack() {
    let db = game();
    let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
    let row = store.add(Kind::Weapon, "w", 0).unwrap().row;
    edit(&mut store, &row, json!({"uncap":5, "transcendence":5, "level":250, "skill_level":20, "plus":99}));
    let snapshot = store.snapshot().unwrap();
    let result = RuntimeCatalog::load(&db).unwrap().resolve(&snapshot);
    assert_eq!(result.candidates[0].disposition, PendingRules { uid: 1 });
    assert_eq!(result.candidates[0].observations.skill_level, Confirmed(SkillLevel::Level(20)));
    db.execute_batch("UPDATE weapons SET max_uncap=5 WHERE id='w'").unwrap();
    let changed = RuntimeCatalog::load(&db).unwrap().resolve(&snapshot);
    assert_eq!(changed.candidates[0].disposition, Withheld(vec![Conflict(Field::Transcendence)]));
    db.execute_batch("UPDATE meta SET value='999' WHERE key='schema_version'").unwrap();
    assert!(matches!(RuntimeCatalog::load(&db), Err(crate::Error::PackSchemaMismatch { .. })));
}

#[test]
fn independent_progression_and_revision_survive_remove_restore() {
    let (mut store, catalog) = setup();
    for (kind, id) in [(Kind::Weapon, "w"), (Kind::Summon, "s")] {
        let a = store.add(kind, id, 0).unwrap().row;
        let b = store.add(kind, id, 1).unwrap().row;
        edit(&mut store, &a, json!({"uncap":0,"plus":0}));
        edit(&mut store, &b, json!({"uncap":5,"transcendence":"none","level":150}));
    }
    let before = store.snapshot().unwrap();
    let result = catalog.resolve(&before);
    for pair in result.candidates.chunks_exact(2) {
        assert_ne!(pair[0].uid, pair[1].uid);
        assert_eq!(pair[0].item_id, pair[1].item_id);
        assert_eq!(pair[0].observations.uncap, Confirmed(0));
        assert_eq!(pair[0].observations.plus, Confirmed(0));
        assert_eq!(pair[1].observations.uncap, Confirmed(5));
        assert_eq!(pair[1].observations.transcendence, Confirmed(Transcendence::None));
        assert_eq!(pair[1].observations.level, Confirmed(150));
    }
    let first = &result.candidates[0];
    store.remove(first.kind, first.uid, first.revision).unwrap();
    let removed = catalog.resolve(&store.snapshot().unwrap());
    assert_eq!(removed.revision, before.revision + 1);
    assert_eq!(removed.candidates, result.candidates[1..]);
    store.restore(first.kind, first.uid).unwrap();
    let restored = catalog.resolve(&store.snapshot().unwrap());
    assert_eq!(restored.revision, before.revision + 2);
    assert_eq!(restored.candidates[0].uid, first.uid);
    assert_eq!(restored.candidates[0].revision, first.revision + 2);
    assert_eq!(catalog.resolve(&before), result);
}

#[test]
fn migration_and_partial_edits_preserve_unverified_fields() {
    let dir = std::env::temp_dir().join(format!("siero-resolution-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join(USER_FILE);
    {
        let db = Connection::open(&path).unwrap();
        db.execute_batch(include_str!("../../../schema/user_v1.sql")).unwrap();
        db.execute_batch("INSERT INTO owned_weapons(weapon_id,uncap,skill_level,awakening)
            VALUES ('w',6,15,'legacy'); PRAGMA user_version=1;").unwrap();
    }
    let db = game();
    let mut store = Store::open(&dir, Items::load(&db).unwrap());
    let catalog = RuntimeCatalog::load(&db).unwrap();
    let old = store.snapshot().unwrap();
    let original = catalog.resolve(&old);
    let c = &original.candidates[0];
    assert_eq!(c.observations.uncap, Unverified(5));
    assert_eq!(c.observations.transcendence, Unverified(Transcendence::Started));
    assert_eq!(c.observations.plus, Absent);
    assert!(c.observations.has_unverified_awakening);
    edit(&mut store, &old.copies[0], json!({"uncap":5}));
    let bytes = std::fs::read(&path).unwrap();
    let current = catalog.resolve(&store.snapshot().unwrap());
    let c = &current.candidates[0];
    assert_eq!(c.source, "v1");
    assert_eq!(c.observations.uncap, Confirmed(5));
    assert_eq!(c.observations.transcendence, Unverified(Transcendence::Started));
    assert_eq!(c.observations.skill_level, Unverified(SkillLevel::Level(15)));
    assert_eq!(bytes, std::fs::read(&path).unwrap());
    drop(store);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn checked_uids_never_alias_and_revisions_are_not_narrowed() {
    let (mut store, catalog) = setup();
    store.add(Kind::Weapon, "w", 0).unwrap();
    let mut snapshot = store.snapshot().unwrap();
    snapshot.revision = i64::MAX;
    snapshot.copies[0].revision = (1 << 53) + 1;
    for uid in [0, i64::from(u32::MAX), -1, i64::from(u32::MAX) + 1, i64::MAX] {
        snapshot.copies[0].uid = uid;
        let result = catalog.resolve(&snapshot);
        let c = &result.candidates[0];
        assert_eq!((result.revision, c.uid, c.revision), (i64::MAX, uid, (1 << 53) + 1));
        assert_eq!(c.disposition, match uid {
            0 => PendingRules { uid: 0 },
            4294967295 => PendingRules { uid: u32::MAX },
            _ => Withheld(vec![UidOutOfRange]),
        });
    }
    snapshot.copies[0].uid = 1;
    snapshot.copies.push(snapshot.copies[0].clone());
    assert!(catalog.resolve(&snapshot).candidates.iter().all(|c| c.disposition == Withheld(vec![DuplicateCopy])));
}

#[test]
fn stale_catalog_and_missing_options_fail_closed_per_copy() {
    let (mut store, _) = setup();
    let weapon = store.add(Kind::Weapon, "w", 0).unwrap().row;
    edit(&mut store, &weapon, json!({"uncap":5}));
    store.add(Kind::Weapon, "k", 0).unwrap();
    store.add(Kind::Character, "c", 0).unwrap();
    store.add(Kind::Summon, "s", 0).unwrap();
    let db = game();
    db.execute_batch("DELETE FROM characters; UPDATE weapons SET max_uncap=4 WHERE id='w';
        UPDATE summons SET rarity='N';").unwrap();
    let catalog = RuntimeCatalog::load(&db).unwrap();
    let mut snapshot = store.snapshot().unwrap();
    let result = catalog.resolve(&snapshot);
    assert_eq!(result.candidates[0].disposition, Withheld(vec![MissingFromEngineCatalog]));
    assert_eq!(result.candidates[1].disposition, Withheld(vec![Conflict(Field::Uncap)]));
    assert_eq!(result.candidates[2].disposition, Withheld(vec![UnresolvedWeaponOptions(vec![1,2])]));
    assert_eq!(result.candidates[3].disposition, Withheld(vec![NotRegisterable]));
    snapshot.copies[1].in_catalog = false;
    snapshot.copies[1].unverified.push(Field::Uncap);
    let result = catalog.resolve(&snapshot);
    assert_eq!(result.candidates[1].disposition, Withheld(vec![MissingFromInventoryCatalog]));
    assert_eq!(result.candidates[1].observations.uncap, Unverified(5));
}

#[test]
fn partial_stages_and_sp_do_not_become_numbers() {
    let (mut store, catalog) = setup();
    let w = store.add(Kind::Weapon, "w", 0).unwrap().row;
    edit(&mut store, &w, json!({"uncap":5,"transcendence":"started","skill_level":"sp","level":150}));
    let snapshot = store.snapshot().unwrap();
    let result = catalog.resolve(&snapshot);
    assert_eq!(result.candidates[0].disposition, Withheld(vec![IncompleteTranscendence, UnsupportedSkillSp]));
    edit(&mut store, &snapshot.copies[0], json!({"uncap":5,"transcendence":2}));
    let result = catalog.resolve(&store.snapshot().unwrap());
    let c = &result.candidates[0];
    assert_eq!(c.observations.level, Unverified(150));
    assert_eq!(c.observations.skill_level, Unverified(SkillLevel::Sp));
    assert_eq!(c.observations.transcendence, Confirmed(Transcendence::Stage(2)));
    assert_eq!(c.disposition, Withheld(vec![IncompleteTranscendence]));
}

#[test]
fn only_a_finished_or_absent_transcendence_waits_for_rules() {
    let (mut store, catalog) = setup();
    store.add(Kind::Weapon, "w", 0).unwrap();
    let mut snapshot = store.snapshot().unwrap();
    snapshot.copies[0].progression.uncap = Some(5);
    let mut stages = vec![(Transcendence::None, true), (Transcendence::Started, false)];
    stages.extend((1..=5).map(|n| (Transcendence::Stage(n), n == 5)));
    for (stage, finished) in stages {
        snapshot.copies[0].progression.transcendence = Some(stage);
        snapshot.copies[0].unverified.clear();
        let c = catalog.resolve(&snapshot).candidates.remove(0);
        // The stage stays as observed. Withholding never lowers it to 5 stars.
        assert_eq!(c.observations.transcendence, Confirmed(stage));
        assert!(!c.transcendence_unresolved);
        assert_eq!(c.disposition, if finished { PendingRules { uid: 1 } } else { Withheld(vec![IncompleteTranscendence]) });
        // An unverified stage neither withholds the copy nor settles the question.
        snapshot.copies[0].unverified.push(Field::Transcendence);
        let c = catalog.resolve(&snapshot).candidates.remove(0);
        assert_eq!(c.observations.transcendence, Unverified(stage));
        assert!(c.transcendence_unresolved);
        assert_eq!(c.disposition, PendingRules { uid: 1 });
    }
}

#[test]
fn unknown_transcendence_is_flagged_only_where_it_matters() {
    let (mut store, catalog) = setup();
    for (kind, id) in [(Kind::Weapon, "w"), (Kind::Summon, "s")] {
        store.add(kind, id, 0).unwrap();
    }
    let mut snapshot = store.snapshot().unwrap();
    // "w" can be transcended and "s" can't. Ownership alone raises no question.
    for (uncap, unverified, flagged) in [(None, false, false), (Some(4), false, false), (Some(5), false, true), (Some(5), true, false)] {
        for c in &mut snapshot.copies {
            c.progression.uncap = uncap;
            c.unverified = if unverified { vec![Field::Uncap] } else { vec![] };
        }
        let result = catalog.resolve(&snapshot);
        assert_eq!(result.candidates.iter().map(|c| c.transcendence_unresolved).collect::<Vec<_>>(), [flagged, false]);
        // It stays unknown and is not a reason to withhold.
        assert!(result.candidates.iter().all(|c| c.observations.transcendence == Absent && c.disposition == PendingRules { uid: 1 }));
    }
}

#[test]
fn unavailable_storage_is_an_error_and_not_an_empty_inventory() {
    let dir = std::env::temp_dir().join(format!("siero-unavailable-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join(USER_FILE);
    let db = game();
    let read = || Store::open(&dir, Items::load(&db).unwrap()).snapshot();

    std::fs::write(&path, "not a database").unwrap();
    assert!(matches!(read(), Err(crate::inventory::Error::StorageUnavailable { .. })));
    assert_eq!(std::fs::read(&path).unwrap(), b"not a database");

    std::fs::remove_file(&path).unwrap();
    Connection::open(&path).unwrap().execute_batch("CREATE TABLE later(x); PRAGMA user_version=99;").unwrap();
    let newer = std::fs::read(&path).unwrap();
    assert_eq!(read(), Err(crate::inventory::Error::NewerDatabase));
    assert_eq!(std::fs::read(&path).unwrap(), newer);

    // Only a successful read of an empty file resolves to nothing registered.
    std::fs::remove_file(&path).unwrap();
    assert!(RuntimeCatalog::load(&db).unwrap().resolve(&read().unwrap()).candidates.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn colliding_rows_come_out_in_one_order() {
    let (mut store, catalog) = setup();
    store.add(Kind::Weapon, "w", 0).unwrap();
    let mut snapshot = store.snapshot().unwrap();
    let mut twin = snapshot.copies[0].clone();
    twin.revision += 1;
    let mut other = twin.clone();
    other.progression.uncap = Some(3);
    snapshot.copies.extend([twin, other]);
    let first = catalog.resolve(&snapshot);
    assert!(first.candidates.iter().all(|c| c.disposition == Withheld(vec![DuplicateCopy])));
    for _ in 0..3 {
        snapshot.copies.rotate_left(1);
        assert_eq!(catalog.resolve(&snapshot), first);
        snapshot.copies.swap(0, 1);
        assert_eq!(catalog.resolve(&snapshot), first);
    }
}

#[test]
#[ignore = "needs the development game pack in SIERO_PACK"]
fn real_catalog_projects_all_registered_items_without_defaulting_options() {
    let db = Connection::open_with_flags(std::env::var_os("SIERO_PACK").unwrap(),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut store = Store::temporary(Items::load(&db).unwrap()).unwrap();
    let catalog = RuntimeCatalog::load(&db).unwrap();
    let ids: Vec<_> = store.catalog().iter().map(|i| (i.kind, i.id.clone())).collect();
    for (kind, id) in &ids {
        store.add(*kind, id, 0).unwrap();
    }
    let snapshot = store.snapshot().unwrap();
    let result = catalog.resolve(&snapshot);
    assert_eq!(result.candidates.len(), ids.len());
    let mut query = db.prepare("SELECT count(DISTINCT ix) FROM weapon_skill_options WHERE weapon_id=?1").unwrap();
    let mut unresolved = 0;
    for (c, row) in result.candidates.iter().zip(&snapshot.copies) {
        assert_eq!((c.kind, c.uid, &c.item_id), (row.kind, row.uid, &row.item_id));
        assert_eq!(c.observations.uncap, Absent);
        let slots = if c.kind == Kind::Weapon {
            usize::try_from(query.query_row([&c.item_id], |r| r.get::<_, i64>(0)).unwrap()).unwrap()
        } else { 0 };
        if slots > 0 {
            assert!(matches!(&c.disposition, Withheld(why) if matches!(why.as_slice(),
                [UnresolvedWeaponOptions(ix)] if ix.len() == slots)));
            unresolved += 1;
        } else {
            assert_eq!(c.disposition, PendingRules { uid: u32::try_from(row.uid).unwrap() });
        }
    }
    assert!(unresolved > 0);
    assert_eq!(snapshot, store.snapshot().unwrap());
    println!("{} identities, {unresolved} with unresolved selectable slots", ids.len());
}

#[test]
#[ignore = "needs the pinned game.sqlite and profiles.json in SIERO_P4_DIR"]
fn complete_p4_profiles_still_build_through_the_confirmed_path() {
    use crate::composition::{desktop, Plan};
    let dir = std::path::PathBuf::from(std::env::var_os("SIERO_P4_DIR").unwrap());
    let db = Connection::open_with_flags(dir.join("game.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let bundle: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(dir.join("profiles.json")).unwrap()).unwrap();
    let raids: std::collections::BTreeSet<_> = bundle.iter().map(|v| v["request"]["raid"].as_str().unwrap()).collect();
    assert_eq!(raids.len(), 7);
    for raid in raids {
        for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
            let build = desktop::preview(&db, &bundle, raid, plan).unwrap().build;
            assert_eq!(build.raid_id, raid);
            assert_eq!(build.selections.weapons.len(), 10);
            assert!(build.selections.weapons.iter().all(|w| w.copy_uid.is_some()));
        }
    }
}
