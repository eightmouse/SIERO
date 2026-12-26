//! Saving a confirmed screenshot import.

use super::*;

/// Adds two w1, completes the first registered w2 and registers a character.
pub(super) fn entries(store: &Store) -> Vec<Entry> {
    let copies = store.snapshot().unwrap().copies;
    let of = |id: &str| copies.iter().filter(|c| c.item_id == id).collect::<Vec<_>>();
    let w2 = of("w2")[0];
    Entry::list_from_json(&json!([
        { "kind": "weapon", "item_id": "w1", "expected_copies": of("w1").len(), "add": [{ "uncap": 4, "level": 150, "skill_level": 15 }, {}], "update": [] },
        { "kind": "weapon", "item_id": "w2", "expected_copies": of("w2").len(), "add": [],
          "update": [{ "uid": w2.uid.to_string(), "revision": w2.revision.to_string(), "changes": { "uncap": 3 } }] },
        { "kind": "character", "item_id": "c1", "expected_copies": 0, "add": [{ "uncap": 5, "transcendence": 5, "level": 150 }], "update": [] },
    ])).unwrap()
}

fn one(kind: &str, id: &str, expected: usize, add: Value) -> Vec<Entry> {
    Entry::list_from_json(&json!([{ "kind": kind, "item_id": id, "expected_copies": expected, "add": add, "update": [] }])).unwrap()
}

#[test]
fn an_import_adds_and_completes_copies_as_one_edit() {
    let dir = Folder::new();
    let mut store = dir.open();
    store.add(Kind::Weapon, "w1", 0).unwrap();
    let w2 = store.add(Kind::Weapon, "w2", 0).unwrap().row;
    let before = store.snapshot().unwrap();
    let done = store.import(&entries(&store)).unwrap();

    assert_eq!((done.added.len(), done.updated.len()), (3, 1));
    assert!(done.added.iter().all(|c| c.source == "import" && c.unverified.is_empty()));
    assert_eq!(done.added[0].progression, Progression { uncap: Some(4), level: Some(150), skill_level: Some(SkillLevel::Level(15)), ..Default::default() });
    assert_eq!(done.added[1].progression, Progression::default(), "nothing read stays unknown");
    assert_eq!(done.added[2].progression.transcendence, Some(Transcendence::Stage(5)));
    // The completed copy is the same one, and how it came to be doesn't change.
    assert_eq!((done.updated[0].uid, done.updated[0].source.as_str(), done.updated[0].progression.uncap), (w2.uid, "manual", Some(3)));

    let after = dir.open().snapshot().unwrap();
    assert_eq!(after.revision, before.revision + 1);
    assert_eq!(after.copies.len(), before.copies.len() + 3);
    assert_eq!(after.copies.iter().find(|c| c.item_id == "w1"), before.copies.iter().find(|c| c.item_id == "w1"), "the registered copy is untouched");
}

#[test]
fn an_import_with_one_bad_entry_saves_nothing() {
    let dir = Folder::new();
    let mut store = dir.open();
    let w1 = store.add(Kind::Weapon, "w1", 0).unwrap().row;
    let w2 = store.add(Kind::Weapon, "w2", 0).unwrap().row;
    let good = entries(&store);
    store.add(Kind::Character, "c2", 0).unwrap();
    let before = store.snapshot().unwrap();
    let update = |uid: i64, revision: i64| Entry { kind: Kind::Weapon, item_id: "w1".into(), expected_copies: 1, add: vec![],
        update: vec![(uid, revision, Change { level: Some(Some(1)), ..Default::default() })] };
    let changed = |e: Error| matches!(e, Error::Changed { .. });

    let mut try_with = |bad: Entry| {
        let mut list: Vec<_> = good.iter().filter(|e| e.item_id != bad.item_id).cloned().collect();
        list.push(bad);
        let e = store.import(&list).unwrap_err();
        assert_eq!(store.snapshot().unwrap(), before, "{e:?}");
        e
    };
    assert!(changed(try_with(one("summon", "s1", 1, json!([{}])).remove(0))), "another number of copies");
    assert!(changed(try_with(update(w1.uid, w1.revision + 1))), "an older revision");
    assert!(changed(try_with(update(w2.uid, w2.revision))), "a copy of another item");
    let twice = Entry { update: vec![update(w1.uid, w1.revision).update[0]; 2], ..update(w1.uid, w1.revision) };
    assert!(changed(try_with(twice)), "one copy completed twice");
    assert_eq!(try_with(one("character", "c2", 1, json!([{}])).remove(0)), Error::AlreadyOwned);
    assert_eq!(try_with(one("character", "c3", 0, json!([{}, {}])).remove(0)), Error::AlreadyOwned);
    assert_eq!(try_with(one("weapon", "nope", 0, json!([{}])).remove(0)), Error::NotInCatalog);
    assert_eq!(try_with(one("weapon", "wb", 0, json!([{}])).remove(0)), Error::NotRegisterable);
    assert_eq!(try_with(one("weapon", "w3", 0, json!([{ "uncap": 5 }])).remove(0)), Error::Invalid { field: "uncap" }, "above the item's maximum");
    assert_eq!(try_with(one("summon", "s1", 0, json!([{ "skill_level": 3 }])).remove(0)), Error::Invalid { field: "skill_level" });

    let double = [one("weapon", "w3", 0, json!([{}])), one("weapon", "w3", 0, json!([{}]))].concat();
    assert_eq!(store.import(&double).unwrap_err(), Error::Invalid { field: "entries" });
    assert_eq!(store.snapshot().unwrap(), before);
    store.import(&good).unwrap();
}

#[test]
fn malformed_entries_are_refused() {
    let ok = json!({ "kind": "weapon", "item_id": "w1", "expected_copies": 0, "add": [{}], "update": [] });
    let with = |key: &str, v: Value| { let mut e = ok.clone(); e[key] = v; Entry::list_from_json(&json!([e])) };
    assert!(Entry::list_from_json(&json!([ok])).is_ok());
    for bad in [json!([]), json!(null), json!({})] {
        assert_eq!(Entry::list_from_json(&bad), Err(Error::Invalid { field: "entries" }));
    }
    assert_eq!(with("typo", json!(1)), Err(Error::Invalid { field: "entries" }));
    assert_eq!(with("expected_copies", json!(-1)), Err(Error::Invalid { field: "entries" }));
    assert_eq!(with("add", json!(vec![json!({}); 5001])), Err(Error::Invalid { field: "entries" }));
    assert_eq!(with("add", json!([{ "lvl": 3 }])), Err(Error::Invalid { field: "changes" }));
    assert_eq!(with("add", json!([null])), Err(Error::Invalid { field: "changes" }));
    assert_eq!(with("update", json!([{ "uid": 1, "revision": "1", "changes": { "level": 1 } }])), Err(Error::Invalid { field: "uid" }));
}

#[test]
fn an_import_killed_at_any_step_is_all_or_nothing() {
    let source = Folder::new();
    let mut store = source.open();
    store.add(Kind::Weapon, "w1", 0).unwrap();
    store.add(Kind::Weapon, "w2", 0).unwrap();
    drop(store);
    let before = source.open().snapshot().unwrap();
    for n in 0.. {
        let dir = Folder::new();
        std::fs::copy(source.file(), dir.file()).unwrap();
        let code = child(&dir.0, "import", Some(n));
        let after = dir.open().snapshot().unwrap();
        if code == 0 {
            assert_eq!((n, after.copies.len()), (3, before.copies.len() + 3));
            break;
        }
        assert_eq!((code, &after), (9, &before), "at {n}");
    }
}

#[test]
fn a_reading_offers_only_what_was_read() {
    let states = json!({ "uncap": "read", "level": "read", "skill": "read" });
    let read = |max, uncap: Value, partial: bool, level: Value, skill: Value| {
        let r = reading(max, &json!({ "uncap": uncap, "transcendence": null, "partial": partial, "level": level, "skill": skill, "states": states }));
        assert_eq!(r.states, states);
        let v = Value::Object(r.changes);
        // Whatever is offered can be saved.
        assert!(v == json!({}) || Change::from_json(&v).is_ok(), "{v}");
        v
    };
    let no = || Value::Null;
    assert_eq!(read(6, json!(6), false, json!(250), json!(20)), json!({ "uncap": 5, "transcendence": 5, "level": 250, "skill_level": 20 }));
    assert_eq!(read(6, json!(5), true, json!(210), json!("SP")), json!({ "uncap": 5, "transcendence": "started", "level": 210, "skill_level": "sp" }));
    assert_eq!(read(6, json!(5), false, json!(200), no()), json!({ "uncap": 5, "transcendence": "none", "level": 200 }));
    assert_eq!(read(5, json!(5), false, no(), no()), json!({ "uncap": 5 }));
    assert_eq!(read(6, json!(0), false, json!(1), json!(1)), json!({ "uncap": 0, "level": 1, "skill_level": 1 }));
    assert_eq!(read(6, no(), false, no(), json!("-")), json!({}), "no skill level shown is not a skill level");
}

/// Runs on a version 3 file that could not be upgraded.
#[test]
fn an_import_works_when_the_upgrade_failed() {
    let dir = Folder::new();
    super::account::version_3(&dir);
    std::fs::write(dir.0.join("backups"), "").unwrap();
    let mut store = dir.open();
    std::fs::remove_file(dir.0.join("backups")).unwrap();
    assert_eq!(version_of(&dir.file()), 3);
    let before = store.snapshot().unwrap().copies.len();
    let done = store.import(&one("weapon", "w3", 0, json!([{ "uncap": 3 }, {}]))).unwrap();
    assert!(done.added.iter().all(|c| c.source == "import"));
    let after = store.snapshot().unwrap();
    assert_eq!(after.copies.len(), before + 2);
    drop(store);
    let store = dir.open();
    assert_eq!((version_of(&dir.file()), store.snapshot().unwrap()), (4, after));
}
