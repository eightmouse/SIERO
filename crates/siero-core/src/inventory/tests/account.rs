//! The account answers in the player file.

use super::*;

const V: [&str; 3] = [V1, include_str!("../../../schema/user_v2.sql"), include_str!("../../../schema/user_v3.sql")];

/// Answers of every kind. Weapon 1 is a w1, weapon 2 a w2.
pub(super) fn old() -> Value {
    json!({
        "version": 1, "classes": ["c-have", "c-both"], "skills": ["s-have", "s-gone-from-catalog"],
        "locked": { "classes": ["c-lack", "c-both"], "skills": ["s-lack"] }, "sub_aura_slots": false,
        "weapon_skills": [{ "uid": "1", "item_id": "w1", "skills": { "1": "atk", "2": "hp" } }],
    })
}

/// The same answers as SIERO gives them back.
fn kept() -> Value {
    json!({
        "version": 1, "classes": ["c-have"], "skills": ["s-gone-from-catalog", "s-have"],
        "locked": { "classes": ["c-lack"], "skills": ["s-lack"] }, "sub_aura_slots": false,
        "weapon_skills": [{ "uid": "1", "item_id": "w1", "skills": { "1": "atk", "2": "hp" }, "removed": false }],
    })
}

fn record(store: &Store) -> Value {
    serde_json::to_value(store.account().unwrap().record).unwrap()
}

/// A file as version 3 left it, with a w1 and a w2 weapon.
pub(super) fn version_3(dir: &Folder) {
    let conn = dir.raw();
    for sql in V { conn.execute_batch(sql).unwrap(); }
    conn.execute_batch("INSERT INTO owned_weapons (weapon_id, item_name, uncap, source) VALUES ('w1', 'Blade', 4, 'manual'), ('w2', 'Axe', 3, 'manual');
        UPDATE inventory_state SET revision = 5; PRAGMA user_version = 3;").unwrap();
}

/// An upgraded file whose answers are taken over.
fn ready(dir: &Folder) -> Store {
    version_3(dir);
    let mut store = dir.open();
    assert!(store.take_over(&old()).unwrap().taken);
    store
}

/// Puts a backup in place like a player does by hand, with SIERO closed.
fn put_back(dir: &Folder, backup: &Path) {
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.0.join(format!("{USER_FILE}{end}")));
    }
    std::fs::copy(backup, dir.file()).unwrap();
}

// ---- the upgrade ----

#[test]
fn every_older_version_gains_empty_tables_and_keeps_its_copies() {
    let old_v1 = Folder::new();
    populated(&old_v1);
    let v3 = Folder::new();
    version_3(&v3);
    let v2 = Folder::new();
    v2.raw().execute_batch(&format!("{} {} INSERT INTO owned_weapons (weapon_id, item_name, source) VALUES ('w1', 'Blade', 'manual'); PRAGMA user_version = 2;", V[0], V[1])).unwrap();
    let blank = Folder::new();
    blank.raw().execute_batch(&format!("{} {} {} PRAGMA user_version = 3;", V[0], V[1], V[2])).unwrap();
    for (dir, from, weapons) in [(&old_v1, 1, 1500), (&v2, 2, 1), (&v3, 3, 2), (&blank, 3, 0)] {
        let before = dump(&dir.file());
        let store = dir.open();
        assert_eq!(store.storage().state, State::Ready, "{:?}", store.storage());
        assert_eq!((version_of(&dir.file()), store.counts().unwrap().weapons), (5, weapons));
        let account = store.account().unwrap();
        assert_eq!((account.origin, account.record.classes.len(), account.record.sub_aura_slots), (Origin::Empty, 0, None));
        let backup = &dir.backups("user-before-v5-")[0];
        assert_eq!((version_of(backup), &dump(backup)), (from, &before));
        if from == 3 {
            let mut after = dump(&dir.file());
            for name in ["account_unlocks", "account_weapon_skills", "account_state", "account_class_equipment"] { after.remove(name).unwrap(); }
            assert_eq!(after, before);
        }
        // The references are watched again once the upgrade is done.
        assert!(store.conn.as_ref().unwrap().execute("INSERT INTO account_weapon_skills VALUES (99999, 1, 'x')", []).is_err());
    }
    // A new file has nothing to back up.
    let new = Folder::new();
    assert_eq!(new.open().account().unwrap().origin, Origin::Empty);
    assert!(new.backups("").is_empty());
}

#[test]
fn an_upgrade_from_version_3_killed_at_any_step_leaves_version_3() {
    let source = Folder::new();
    version_3(&source);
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
        assert_eq!((version_of(&dir.file()), dump(&dir.file())), (3, before.clone()), "at {n}");
        assert_eq!(dir.open().storage().state, State::Ready, "at {n}");
    }
    assert_eq!(stopped, 6);
}

/// Copies don't depend on the account answers, so they work until the next start upgrades the file.
#[test]
fn a_failed_upgrade_from_version_3_keeps_the_copies_usable() {
    let dir = Folder::new();
    version_3(&dir);
    let before = dump(&dir.file());
    let blocked = dir.0.join("backups");
    std::fs::write(&blocked, "").unwrap();
    let mut store = dir.open();
    assert_eq!(store.storage(), &Storage { state: State::Ready, reason: None });
    assert_eq!((version_of(&dir.file()), dump(&dir.file())), (3, before));
    let copies = store.snapshot().unwrap().copies;
    assert_eq!(copies.len(), 2);
    for refused in [
        store.account().unwrap_err(), store.take_over(&old()).unwrap_err(), store.set_sub_aura_slots(None).unwrap_err(),
        store.set_unlocks(Which::Class, &["a".into()], Some(true)).unwrap_err(), store.set_weapon_skill(1, 1, Some("a")).unwrap_err(),
    ] {
        let shown = serde_json::to_value(&refused).unwrap();
        assert_eq!(shown["code"], "upgrade_failed");
        assert!(shown["reason"].as_str().unwrap().starts_with("SIERO "), "{shown}");
    }
    // An edit still needs its backup.
    assert!(matches!(store.add(Kind::Weapon, "w1", 1), Err(Error::NotSaved { .. })));
    std::fs::remove_file(&blocked).unwrap();
    let added = store.add(Kind::Weapon, "w1", 1).unwrap().row;
    store.remove(Kind::Weapon, added.uid, added.revision).unwrap();
    store.restore(Kind::Weapon, added.uid).unwrap();
    store.update(Kind::Weapon, copies[0].uid, copies[0].revision, all(full())).unwrap();
    assert!(matches!(store.account(), Err(Error::UpgradeFailed { .. })), "only a start tries again");
    let edited = store.snapshot().unwrap();
    drop(store);

    let mut store = dir.open();
    assert_eq!((version_of(&dir.file()), store.snapshot().unwrap()), (5, edited));
    assert!(store.take_over(&old()).unwrap().taken);
    assert_eq!(record(&store), kept());
    assert_eq!(dir.backups("user-before-v5-").len(), 1);
}

/// A window that could not upgrade stays right when another one does it later.
#[test]
fn a_later_window_can_upgrade_beside_one_that_could_not() {
    let dir = Folder::new();
    version_3(&dir);
    std::fs::write(dir.0.join("backups"), "").unwrap();
    let mut first = dir.open();
    std::fs::remove_file(dir.0.join("backups")).unwrap();
    let mut second = dir.open();
    second.take_over(&old()).unwrap();
    first.add(Kind::Weapon, "w1", 1).unwrap();
    assert!(matches!(first.set_sub_aura_slots(Some(true)), Err(Error::UpgradeFailed { .. })));
    assert_eq!((second.snapshot().unwrap().copies.len(), record(&second)), (3, kept()));
}

#[test]
fn a_failed_upgrade_never_opens_an_older_or_damaged_file() {
    // Version 2 stores its copies differently.
    let two = Folder::new();
    for sql in &V[..2] { two.raw().execute_batch(sql).unwrap(); }
    two.raw().execute_batch("PRAGMA user_version = 2;").unwrap();
    // Damage inside an index passes the quick check made before opening.
    let index = Folder::new();
    version_3(&index);
    let conn = index.raw();
    conn.execute_batch("CREATE INDEX names ON owned_weapons (item_name)").unwrap();
    let number = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap() as usize;
    let (page, size) = (number("SELECT rootpage FROM sqlite_master WHERE name = 'names'"), number("PRAGMA page_size"));
    let _ = conn.close();
    let mut bytes = std::fs::read(index.file()).unwrap();
    let names = &mut bytes[(page - 1) * size..page * size];
    let at = names.windows(5).position(|w| w == b"Blade").unwrap();
    names[at + 4] = b'f';
    std::fs::write(index.file(), bytes).unwrap();
    assert_eq!(rows(&index.raw(), "PRAGMA quick_check(1)"), rows(&two.raw(), "PRAGMA quick_check(1)"));
    for (dir, version) in [(two, 2), (index, 3)] {
        std::fs::write(dir.0.join("backups"), "").unwrap();
        let store = dir.open();
        assert_eq!(store.storage().state, State::Unavailable, "version {version}");
        assert!(store.snapshot().is_err());
        drop(store);
        assert_eq!(version_of(&dir.file()), version);
    }
}

/// A later version can rebuild the weapons like version 2 did, and a lost reference is noticed.
#[test]
fn a_rebuild_keeps_references_and_a_broken_one_stops_the_upgrade_and_the_backup() {
    let dir = Folder::new();
    let mut store = ready(&dir);
    let conn = store.conn.as_ref().unwrap();
    let rebuild = "BEGIN; CREATE TABLE n AS SELECT * FROM owned_weapons; DROP TABLE owned_weapons;";
    assert!(conn.execute_batch(rebuild).is_err());
    conn.execute_batch("ROLLBACK").unwrap();
    conn.execute_batch(&format!("PRAGMA foreign_keys = OFF; {rebuild} ROLLBACK;")).unwrap();

    conn.execute("INSERT INTO account_weapon_skills VALUES (99, 1, 'x')", []).unwrap();
    let refused = store.set_sub_aura_slots(Some(true)).unwrap_err();
    assert!(matches!(&refused, Error::NotSaved { reason } if reason == "The backup failed. The backup differs from the original."), "{refused:?}");
    assert!(dir.backups("user-edit-").is_empty());
    drop(store);
    dir.raw().execute_batch("PRAGMA user_version = 3; DROP TABLE account_unlocks; DROP TABLE account_state; DROP TABLE account_class_equipment; ALTER TABLE account_weapon_skills RENAME TO other;").unwrap();
    let store = dir.open();
    assert_eq!(store.storage(), &Storage { state: State::Unavailable, reason: Some("The backup differs from the original.".into()) });
    assert_eq!(version_of(&dir.file()), 3);
}

/// Version 2 rebuilds the weapons. Another table that refers to them has to survive that.
#[test]
fn an_upgrade_that_rebuilds_a_table_keeps_what_refers_to_it() {
    let dir = Folder::new();
    populated(&dir);
    dir.raw().execute_batch("CREATE TABLE notes (uid INTEGER REFERENCES owned_weapons(uid)); INSERT INTO notes VALUES (1), (1500);").unwrap();
    let store = dir.open();
    assert_eq!(store.storage(), &Storage { state: State::Ready, reason: None });
    let conn = store.conn.as_ref().unwrap();
    assert_eq!(rows(conn, "SELECT n.uid FROM notes n JOIN owned_weapons USING (uid) ORDER BY 1").len(), 2);
    assert!(conn.execute("INSERT INTO notes VALUES (99999)", []).is_err());
}

// ---- taking over ----

#[test]
fn answers_are_taken_over_once() {
    let dir = Folder::new();
    version_3(&dir);
    let mut store = dir.open();
    let first = store.take_over(&old()).unwrap();
    assert!(first.taken && first.left_out.is_empty());
    assert_eq!((first.account.origin, serde_json::to_value(&first.account.record).unwrap()), (Origin::Set, kept()));
    // Another window comes second, with something else.
    let second = dir.open().take_over(&json!({ "version": 1, "classes": ["other"] })).unwrap();
    assert_eq!((second.taken, second.account), (false, first.account.clone()));
    // What SIERO gives back can be taken over again as it is.
    assert_eq!(serde_json::to_value(&first).unwrap()["account"]["origin"], json!("set"));
    assert_eq!(store.snapshot().unwrap().revision, 5);
    // It is neither an edit nor the session's backup.
    assert!(dir.backups("user-edit-").is_empty());
    store.add(Kind::Weapon, "w3", 0).unwrap();
    assert_eq!(record(&Store::open(&dir.0, items())), kept());
    let backup = &dump(&dir.backups("user-edit-")[0]);
    assert_eq!((backup["owned_weapons"].len(), backup["account_unlocks"].len()), (2, 5));
}

#[test]
fn a_missing_or_odd_record_ends_in_set_without_inventing_answers() {
    for given in [json!(null), json!({}), json!({ "version": null, "classes": "x", "skills": [1, "", null], "locked": 3, "sub_aura_slots": "yes",
        "weapon_skills": [7, { "uid": 1, "item_id": "w1", "skills": { "1": "a" } }, { "uid": "1", "item_id": "w1", "skills": { "1": 2, "x": "a", "01": "a", "-1": "a" } }] })] {
        let dir = Folder::new();
        version_3(&dir);
        let taken = dir.open().take_over(&given).unwrap();
        assert!(taken.taken && taken.left_out.is_empty(), "{given}");
        assert_eq!(taken.account.origin, Origin::Set);
        assert_eq!(serde_json::to_value(taken.account.record).unwrap(), json!({ "version": 1, "classes": [], "skills": [],
            "locked": { "classes": [], "skills": [] }, "sub_aura_slots": null, "weapon_skills": [] }), "{given}");
    }
}

#[test]
fn skills_of_another_or_missing_copy_are_left_out_and_reported() {
    let dir = Folder::new();
    version_3(&dir);
    let entry = |uid: &str, item: &str, key: &str| json!({ "uid": uid, "item_id": item, "skills": { "1": key } });
    let given = json!({ "weapon_skills": [entry("1", "w1", "first"), entry("1", "w1", "second"), entry("2", "w1", "other"), entry("9", "w1", "gone"),
        entry("01", "w1", "odd"), entry("99999999999999999999", "w1", "huge")] });
    let taken = dir.open().take_over(&given).unwrap();
    assert_eq!(taken.account.record.weapon_skills.iter().map(|w| (w.uid, w.skills[&1].as_str())).collect::<Vec<_>>(), [(1, "first")]);
    assert_eq!(taken.left_out.iter().map(|l| (l.uid.as_str(), l.item_id.as_str(), l.skills["1"].as_str())).collect::<Vec<_>>(),
        [("2", "w1", "other"), ("9", "w1", "gone"), ("01", "w1", "odd"), ("99999999999999999999", "w1", "huge")]);
}

#[test]
fn a_newer_record_changes_nothing_and_items_can_still_be_added() {
    let dir = Folder::new();
    version_3(&dir);
    let mut store = dir.open();
    for (given, field) in [(json!({ "version": 2, "classes": ["x"] }), "version"), (json!([1]), "record"), (json!("text"), "record")] {
        assert_eq!(store.take_over(&given).unwrap_err(), Error::Invalid { field });
        assert_eq!(store.account().unwrap().origin, Origin::Empty);
    }
    // No answer before the old ones are in, or they would be lost. A refused one makes no backup.
    assert_eq!(store.set_unlocks(Which::Class, &["a".into()], Some(true)).unwrap_err(), Error::AccountNotTakenOver);
    assert_eq!(store.set_sub_aura_slots(None).unwrap_err(), Error::AccountNotTakenOver);
    assert_eq!(store.set_weapon_skill(1, 1, Some("a")).unwrap_err(), Error::AccountNotTakenOver);
    assert!(dir.backups("user-edit-").is_empty());
    store.add(Kind::Weapon, "w3", 0).unwrap();
    assert!(store.take_over(&old()).unwrap().taken);
    assert_eq!(record(&store), kept());
}

#[test]
fn windows_starting_together_take_over_once() {
    for _ in 0..5 {
        let dir = Folder::new();
        version_3(&dir);
        let starts: Vec<_> = (0..4).map(|_| command(&dir.0, "take_over").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()).collect();
        for mut c in starts { assert!(c.wait().unwrap().success()); }
        assert_eq!(record(&dir.open()), kept());
        assert_eq!(dir.backups("").len(), 1);
    }
}

// ---- answering ----

#[test]
fn three_answers_stay_apart_and_only_the_named_ones_change() {
    let dir = Folder::new();
    let mut store = ready(&dir);
    let revision = store.snapshot().unwrap().revision;
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // A second window with its own view of the file.
    let mut other = dir.open();
    other.set_unlocks(Which::Skill, &ids(&["s-new"]), Some(true)).unwrap();
    let got = store.set_unlocks(Which::Class, &ids(&["c-have", "c-new", "c-lack", "c-new"]), Some(false)).unwrap().record;
    assert_eq!((got.classes, got.locked.classes), (ids(&[]), ids(&["c-have", "c-lack", "c-new"])));
    assert_eq!(got.skills, ids(&["s-gone-from-catalog", "s-have", "s-new"]));
    let got = other.set_unlocks(Which::Class, &ids(&["c-have", "never-said"]), None).unwrap().record;
    assert_eq!(got.locked.classes, ids(&["c-lack", "c-new"]));
    for open in [Some(true), None, Some(false)] {
        assert_eq!(store.set_sub_aura_slots(open).unwrap().record.sub_aura_slots, open);
        assert_eq!(other.account().unwrap().record.sub_aura_slots, open);
    }
    assert_eq!(store.set_unlocks(Which::Class, &[], Some(true)).unwrap_err(), Error::Invalid { field: "ids" });
    assert_eq!(store.set_unlocks(Which::Class, &ids(&["a", ""]), Some(true)).unwrap_err(), Error::Invalid { field: "ids" });
    assert_eq!(store.snapshot().unwrap().revision, revision);
}

#[test]
fn grouped_weapon_skill_levels_are_atomic_and_leave_configurations_alone() {
    let dir = Folder::new();
    let mut store = ready(&dir);
    let id = "1040401500";
    add_reviewed_item(&mut store, id, "omega", 5);
    let at = |store: &mut Store, count, stars, sl| {
        let row = store.add(Kind::Weapon, id, count).unwrap().row;
        store.edit(Kind::Weapon, row.uid, row.revision,
            Change::from_json(&json!({"uncap": stars, "skill_level": sl})).unwrap()).unwrap()
    };
    let first = at(&mut store, 0, 4, 15);
    let second = at(&mut store, 1, 3, 8);
    let excluded = store.add(Kind::Weapon, id, 2).unwrap().row;
    let excluded = store.update(Kind::Weapon, excluded.uid, excluded.revision,
        Change::from_json(&json!({"skill_level": 9, "plus": 7})).unwrap()).unwrap();
    let other = store.snapshot().unwrap().copies.into_iter().find(|c| c.item_id == "w2").unwrap();
    store.set_weapon_skill(second.uid, 1, Some("charge")).unwrap();
    let config = record(&store);
    let before = store.snapshot().unwrap();
    let a = (first.uid, first.revision);
    let b = (second.uid, second.revision);
    for targets in [vec![], vec![a, a], vec![a, (other.uid, other.revision)]] {
        assert_eq!(store.update_weapon_skill_levels(id, &targets, Some(SkillLevel::Level(10))).unwrap_err(),
            Error::Invalid { field: "targets" });
    }
    assert!(matches!(store.update_weapon_skill_levels(id, &[a, (b.0, b.1 + 1)], None), Err(Error::Changed { .. })));
    assert_eq!(store.update_weapon_skill_levels(id, &[a, b], Some(SkillLevel::Level(0))).unwrap_err(),
        Error::Invalid { field: "skill_level" });
    // SL15 is legal for the first copy, but outside the batch intersection because the second is 3-star.
    assert_eq!(store.update_weapon_skill_levels(id, &[a, b], Some(SkillLevel::Level(15))).unwrap_err(),
        Error::Invalid { field: "skill_level" });
    assert_eq!(store.snapshot().unwrap(), before);

    // A failure while saving the second copy rolls back the first update as well.
    dir.raw().execute_batch(&format!("CREATE TRIGGER reject_group_save BEFORE UPDATE OF skill_level ON owned_weapons
        WHEN old.uid = {} BEGIN SELECT RAISE(ABORT, 'test write failure'); END;", a.0)).unwrap();
    assert!(matches!(store.update_weapon_skill_levels(id, &[b, a], Some(SkillLevel::Level(10))), Err(Error::NotSaved { .. })));
    assert_eq!(store.snapshot().unwrap(), before);
    dir.raw().execute_batch("DROP TRIGGER reject_group_save;").unwrap();

    let saved = store.update_weapon_skill_levels(id, &[b, a], Some(SkillLevel::Level(10))).unwrap();
    assert_eq!(saved.iter().map(|c| (c.uid, c.revision, c.progression.uncap, c.progression.skill_level)).collect::<Vec<_>>(),
        [(b.0, b.1 + 1, Some(3), Some(SkillLevel::Level(10))), (a.0, a.1 + 1, Some(4), Some(SkillLevel::Level(10)))]);
    let after = store.snapshot().unwrap();
    assert_eq!(after.revision, before.revision + 1);
    assert!(after.copies.contains(&excluded));
    assert_eq!(record(&store), config);

    let cleared = store.update_weapon_skill_levels(id, &[(a.0, a.1 + 1)], None).unwrap();
    assert_eq!(cleared[0].progression.skill_level, None);
    store.remove(Kind::Weapon, b.0, b.1 + 1).unwrap();
    let after_removal = store.snapshot().unwrap();
    assert!(matches!(store.update_weapon_skill_levels(id, &[(a.0, a.1 + 2), (b.0, b.1 + 2)], None), Err(Error::Changed { .. })));
    assert_eq!(store.snapshot().unwrap(), after_removal);
}

#[test]
fn weapon_skills_belong_to_one_copy_and_survive_a_removal() {
    let dir = Folder::new();
    let mut store = ready(&dir);
    let skills = |a: &Account| a.record.weapon_skills.iter().map(|w| (w.uid, w.skills.clone().into_values().collect::<Vec<_>>().join("+"), w.removed)).collect::<Vec<_>>();
    store.set_weapon_skill(2, 1, Some("ca")).unwrap();
    let now = store.set_weapon_skill(1, 2, None).unwrap();
    assert_eq!(skills(&now), [(1, "atk".into(), false), (2, "ca".into(), false)]);

    let copy = store.snapshot().unwrap().copies.into_iter().find(|c| c.uid == 1).unwrap();
    store.remove(Kind::Weapon, 1, copy.revision).unwrap();
    let removed = store.account().unwrap();
    assert_eq!(skills(&removed), [(1, "atk".into(), true), (2, "ca".into(), false)]);
    assert_eq!(store.set_weapon_skill(1, 1, Some("x")).unwrap_err(), Error::Changed { rows: vec![] });
    assert_eq!(store.set_weapon_skill(77, 1, Some("x")).unwrap_err(), Error::Changed { rows: vec![] });
    assert_eq!(store.set_weapon_skill(2, 1, Some("")).unwrap_err(), Error::Invalid { field: "skill" });
    store.restore(Kind::Weapon, 1).unwrap();
    assert_eq!(skills(&store.account().unwrap()), skills(&now));
    // Nothing left to say about a copy: it isn't listed.
    assert_eq!(skills(&store.set_weapon_skill(1, 1, None).unwrap()), [(2, "ca".into(), false)]);
    assert_eq!((slot_from("3"), slot_from("03"), slot_from("-1"), slot_from("")), (Ok(3), Err(Error::Invalid { field: "slot" }),
        Err(Error::Invalid { field: "slot" }), Err(Error::Invalid { field: "slot" })));
}

#[test]
fn an_answer_killed_at_any_step_is_all_or_nothing() {
    let source = Folder::new();
    drop(ready(&source));
    let fresh = Folder::new();
    version_3(&fresh);
    drop(fresh.open());
    // The steps of each: begun, one for every unlock, written. Taking over has its own four.
    for (what, from, steps) in [("have_all", &source, 5), ("slots", &source, 2), ("weapon_skill", &source, 2), ("take_over", &fresh, 4)] {
        let before = from.open().account().unwrap();
        let copies = from.open().snapshot().unwrap();
        let mut stopped = 0;
        for n in 0.. {
            let dir = Folder::new();
            put_back(&dir, &from.file());
            let code = child(&dir.0, what, Some(n));
            let store = dir.open();
            assert_eq!(store.snapshot().unwrap(), copies, "{what} at {n}");
            if code == 0 {
                assert_ne!(store.account().unwrap(), before, "{what}");
                break;
            }
            assert_eq!((code, store.account().unwrap()), (9, before.clone()), "{what} at {n}");
            stopped += 1;
        }
        assert_eq!(stopped, steps, "{what}");
    }
}

#[test]
fn a_failed_answer_changes_nothing() {
    let dir = Folder::new();
    let mut store = ready(&dir);
    let blocked = dir.0.join("backups-kept");
    std::fs::rename(dir.0.join("backups"), &blocked).unwrap();
    std::fs::write(dir.0.join("backups"), "").unwrap();
    assert!(matches!(store.set_sub_aura_slots(Some(true)), Err(Error::NotSaved { reason }) if reason.starts_with("The backup failed.")));
    assert_eq!(record(&store), kept());
    std::fs::remove_file(dir.0.join("backups")).unwrap();
    std::fs::rename(&blocked, dir.0.join("backups")).unwrap();

    // Another program holds the file.
    store.conn.as_ref().unwrap().busy_timeout(std::time::Duration::from_millis(50)).unwrap();
    let holder = dir.raw();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(matches!(store.set_sub_aura_slots(Some(true)), Err(Error::NotSaved { .. })));
    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(record(&store), kept());

    // The disk is full in the middle of a long list.
    store.set_sub_aura_slots(Some(false)).unwrap();
    let conn = store.conn.as_ref().unwrap();
    let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
    conn.query_row(&format!("PRAGMA max_page_count = {}", pages + 2), [], |r| r.get::<_, i64>(0)).unwrap();
    let many: Vec<_> = (0..5000).map(|n| format!("a-long-identifier-{n}")).collect();
    let full = store.set_unlocks(Which::Skill, &many, Some(true)).unwrap_err();
    assert!(matches!(&full, Error::NotSaved { reason } if reason == "The disk is full."), "{full:?}");
    assert_eq!(record(&store), kept());
}

// ---- backups ----

#[test]
fn a_backup_with_answers_brings_them_back_with_the_copies() {
    let dir = Folder::new();
    drop(ready(&dir));
    let mut store = dir.open();
    let added = store.add(Kind::Weapon, "w1", 1).unwrap().row.uid;
    store.set_weapon_skill(added, 1, Some("new")).unwrap();
    store.set_unlocks(Which::Class, &["c-have".into()], Some(false)).unwrap();
    let newer = record(&store);
    drop(store);
    // One backup for the session, whichever edit came first.
    let backup = dir.backups("user-edit-");
    assert_eq!(backup.len(), 1);
    put_back(&dir, &backup[0]);
    let mut store = dir.open();
    assert_eq!(record(&store), kept());
    // The window's copy is newer, but the file's answers belong to these copies.
    let again = store.take_over(&newer).unwrap();
    assert!(!again.taken);
    assert_eq!(serde_json::to_value(again.account.record).unwrap(), kept());
    // The next copy gets the number again, and none of the lost copy's skills.
    assert_eq!(store.add(Kind::Weapon, "w1", 1).unwrap().row.uid, added);
    assert_eq!(record(&store), kept());
}

#[test]
fn a_backup_from_before_takes_the_answers_of_this_computer_again() {
    let dir = Folder::new();
    let mut store = ready(&dir);
    let copy = store.snapshot().unwrap().copies[0].clone();
    store.remove(Kind::Weapon, copy.uid, copy.revision).unwrap();
    let added = store.add(Kind::Weapon, "w3", 0).unwrap().row.uid;
    store.set_weapon_skill(added, 1, Some("new")).unwrap();
    // The window's second copy holds the removed copy too, marked.
    let window = record(&store);
    assert_eq!(window["weapon_skills"][0]["removed"], json!(true));
    drop(store);
    put_back(&dir, &dir.backups("user-before-v5-")[0]);
    assert_eq!(version_of(&dir.file()), 3);
    let mut store = dir.open();
    let taken = store.take_over(&window).unwrap();
    assert!(taken.taken);
    assert_eq!(taken.left_out.iter().map(|l| l.uid.clone()).collect::<Vec<_>>(), [added.to_string()]);
    // Weapon 1 is there again, so its skills are too.
    assert_eq!(serde_json::to_value(taken.account.record).unwrap(), kept());
    assert_eq!(dir.backups("user-before-v5-").len(), 2);
}

#[test]
fn a_session_with_only_answers_uses_one_of_five_backups() {
    let dir = Folder::new();
    drop(ready(&dir));
    for n in 0..7 {
        let mut store = dir.open();
        for open in [Some(true), Some(false)] { store.set_sub_aura_slots(open).unwrap(); }
        store.set_unlocks(Which::Class, &[format!("n{n}")], Some(true)).unwrap();
    }
    let kept: Vec<_> = dir.backups("user-edit-").iter().map(|p| dump(p)["account_unlocks"].len()).collect();
    assert_eq!(kept, [7, 8, 9, 10, 11]);
}

// ---- other states ----

#[test]
fn a_temporary_inventory_answers_from_the_start() {
    let mut store = Store::temporary(items()).unwrap();
    assert_eq!(store.account().unwrap().origin, Origin::Set);
    assert!(!store.take_over(&old()).unwrap().taken);
    assert!(store.account().unwrap().record.classes.is_empty());
    let uid = store.add(Kind::Weapon, "w1", 0).unwrap().row.uid;
    assert_eq!(store.set_weapon_skill(uid, 1, Some("a")).unwrap().record.weapon_skills.len(), 1);
}

#[test]
fn an_unusable_file_refuses_answers_with_its_reason() {
    let newer = Folder::new();
    newer.raw().execute_batch("CREATE TABLE future (x); PRAGMA user_version = 6;").unwrap();
    let garbage = Folder::new();
    std::fs::write(garbage.file(), "not a database".repeat(100)).unwrap();
    for (dir, is_newer) in [(newer, true), (garbage, false)] {
        let before = std::fs::read(dir.file()).unwrap();
        let mut store = dir.open();
        for refused in [store.account().unwrap_err(), store.take_over(&old()).unwrap_err(), store.set_sub_aura_slots(None).unwrap_err()] {
            assert!(if is_newer { refused == Error::NewerDatabase } else { matches!(refused, Error::StorageUnavailable { .. }) }, "{refused:?}");
        }
        drop(store);
        assert_eq!(std::fs::read(dir.file()).unwrap(), before);
    }
    assert_eq!(serde_json::to_value(Error::AccountNotTakenOver).unwrap(), json!({ "code": "account_not_taken_over" }));
}

#[test]
fn class_equipment_migrates_v4_and_roundtrips_independently_of_copies_and_unlocks() {
    const ITEM: &str = "manatura:leviathan-mino";
    let dir = Folder::new();
    version_3(&dir);
    let conn = dir.raw();
    conn.execute_batch(include_str!("../../../schema/user_v4.sql")).unwrap();
    conn.execute_batch("PRAGMA user_version = 4;
        UPDATE account_state SET origin = 'set', sub_aura_slots = 1;
        INSERT INTO account_unlocks VALUES ('class', '130401_wa', 0);
        INSERT INTO account_weapon_skills VALUES (1, 1, 'atk');
        UPDATE owned_weapons SET revision = 3 WHERE uid = 1;").unwrap();
    drop(conn);
    let before = dump(&dir.file());
    let mut store = dir.open();
    assert_eq!(version_of(&dir.file()), 5);
    let mut upgraded = dump(&dir.file());
    assert!(upgraded.remove("account_class_equipment").unwrap().is_empty());
    assert_eq!(upgraded, before);
    let backup = &dir.backups("user-before-v5-")[0];
    assert_eq!((version_of(backup), dump(backup)), (4, before));

    let (initial, answers) = store.snapshot_with_class_equipment().unwrap();
    assert!(answers.is_empty());
    let stored_record = store.account().unwrap().record;
    assert!(matches!(store.set_class_equipment("unknown-id", Some(true)), Err(Error::Invalid { field: "id" })));
    for value in [Some(true), Some(false), None] {
        let account = store.set_class_equipment(ITEM, value).unwrap();
        assert_eq!(account.record, stored_record);
        assert_eq!(account.class_equipment.get(ITEM).copied(), value);
        let wire = serde_json::to_value(account).unwrap();
        assert_eq!(wire.get("class_equipment").and_then(|items| items.get(ITEM)).and_then(Value::as_bool), value);
        drop(store);
        store = dir.open();
        let (snapshot, answers) = store.snapshot_with_class_equipment().unwrap();
        assert_eq!(snapshot, initial);
        assert_eq!(answers.get(ITEM).copied(), value);
    }
}
