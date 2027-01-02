//! Opening, upgrading and backing up the player file.
//!
//! A file that cannot be used is left as it is. It is never replaced by an empty one.

use std::path::Path;
use std::time::{Duration, SystemTime};

use rusqlite::{Batch, Connection, OpenFlags};

use super::{Error, Items, Result, State, Storage, Store};

pub const USER_FILE: &str = "user.sqlite";

/// Applied in order. Index + 1 = the `user_version` it brings the file to.
const MIGRATIONS: &[&str] = &[
    include_str!("../../schema/user_v1.sql"),
    include_str!("../../schema/user_v2.sql"),
    include_str!("../../schema/user_v3.sql"),
    include_str!("../../schema/user_v4.sql"),
    include_str!("../../schema/user_v5.sql"),
];
const CURRENT: i64 = MIGRATIONS.len() as i64;
/// The version that only lacks the account answers. Its copies are stored as in version 4.
const WITHOUT_ACCOUNT: i64 = 3;

/// Routine backups kept. Upgrade backups are never deleted.
const KEEP: usize = 5;

#[derive(Debug)]
pub(super) enum Refused {
    Newer,
    Other(String),
}

impl From<rusqlite::Error> for Refused {
    fn from(e: rusqlite::Error) -> Self {
        Refused::Other(plain(&e))
    }
}

impl From<std::io::Error> for Refused {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind;
        Refused::Other(match e.kind() {
            ErrorKind::StorageFull => FULL.into(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => READ_ONLY.into(),
            _ => format!("SIERO can't use its data folder ({:?}).", e.kind()),
        })
    }
}

const FULL: &str = "The disk is full.";
const READ_ONLY: &str = "SIERO isn't allowed to write to its data folder.";

/// A database error as a sentence for the player. An unusual one keeps its code, for a bug report.
pub(super) fn plain(e: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode;
    match e.sqlite_error_code() {
        Some(ErrorCode::DiskFull) => FULL.into(),
        Some(ErrorCode::ReadOnly | ErrorCode::PermissionDenied) => READ_ONLY.into(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => "Another program is using the file.".into(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => DAMAGED.into(),
        Some(code) => format!("The file could not be used ({code:?})."),
        None => "The file could not be used.".into(),
    }
}

const DAMAGED: &str = "The file is damaged.";

pub(super) type Opened<T> = std::result::Result<T, Refused>;

impl Store {
    /// Opens the player file in `dir`, creating or upgrading it if needed. Always gives a
    /// store: one that cannot be used says why in `storage()`.
    pub fn open(dir: &Path, items: Items) -> Self {
        let (conn, state, reason, not_upgraded) = match open_file(dir) {
            Ok((conn, not_upgraded)) => (Some(conn), State::Ready, None, not_upgraded),
            Err(Refused::Newer) => (None, State::NewerDatabase, None, None),
            Err(Refused::Other(reason)) => (None, State::Unavailable, Some(reason), None),
        };
        Store { items, conn, storage: Storage { state, reason }, dir: Some(dir.to_path_buf()), backed_up: false, not_upgraded }
    }

    /// An empty Inventory in memory, for qualification and tests.
    pub fn temporary(items: Items) -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        for sql in MIGRATIONS {
            conn.execute_batch(sql)?;
        }
        // Nothing to take over: it starts without answers.
        conn.execute("UPDATE account_state SET origin = 'set'", [])?;
        let storage = Storage { state: State::Temporary, reason: None };
        Ok(Store { items, conn: Some(conn), storage, dir: None, backed_up: true, not_upgraded: None })
    }

    /// The routine backup before a session's first edit. If it fails, so does the edit.
    pub(super) fn back_up_once(&mut self) -> Result<()> {
        if self.backed_up {
            return Ok(());
        }
        if let Some(dir) = &self.dir {
            let backups = dir.join("backups");
            let conn = self.conn()?;
            conn.execute_batch("BEGIN IMMEDIATE")?;
            let done = read_only(&dir.join(USER_FILE)).map_err(Refused::from).and_then(|source| back_up(&source, &backups, "user-edit-"));
            conn.execute_batch("ROLLBACK")?;
            if let Err(Refused::Other(reason)) = done {
                return Err(Error::NotSaved { reason: format!("The backup failed. {reason}") });
            }
            prune(&backups);
        }
        self.backed_up = true;
        Ok(())
    }
}

/// Also says why a file stayed at the version without account answers.
fn open_file(dir: &Path) -> Opened<(Connection, Option<String>)> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(USER_FILE);
    if path.exists() {
        inspect(&path)?;
    }
    let conn = Connection::open(&path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    use_wal(&conn)?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    // Rebuilding a table that another one refers to fails while they are on, and they can't be
    // switched inside the transaction. The upgrade checks the references itself.
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let mut not_upgraded = None;
    if version(&conn)? != CURRENT {
        // Dropping the connection on an error rolls everything back.
        conn.execute_batch("BEGIN IMMEDIATE")?;
        let done = upgrade(&conn, &path, &dir.join("backups")).and_then(|()| Ok(conn.execute_batch("COMMIT")?));
        if let Err(e) = done {
            // Some errors have rolled back already.
            if !conn.is_autocommit() {
                conn.execute_batch("ROLLBACK")?;
            }
            match e {
                Refused::Other(reason) if usable_without_account(&conn)? => not_upgraded = Some(reason),
                e => return Err(e),
            }
        }
    }
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok((conn, not_upgraded))
}

/// Whether the copies can be used although the upgrade failed. The next start tries it again.
fn usable_without_account(conn: &Connection) -> rusqlite::Result<bool> {
    let health: String = conn.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    Ok(version(conn)? == WITHOUT_ACCOUNT && health == "ok" && references_hold(conn)?)
}

fn version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.pragma_query_value(None, "user_version", |r| r.get(0))
}

fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    Ok(conn)
}

/// Looks at an existing file without writing to it.
fn inspect(path: &Path) -> Opened<()> {
    let conn = read_only(path)?;
    let found = version(&conn)?;
    if found > CURRENT {
        return Err(Refused::Newer);
    }
    let health: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if health != "ok" {
        return Err(Refused::Other(DAMAGED.into()));
    }
    let tables: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| r.get(0))?;
    if found < 0 || (found == 0 && tables > 0) {
        return Err(Refused::Other("The file doesn't belong to SIERO.".into()));
    }
    Ok(())
}

/// Switching to WAL ignores the busy timeout, so several windows starting together retry.
fn use_wal(conn: &Connection) -> rusqlite::Result<()> {
    let mut tries = 0;
    loop {
        match conn.pragma_update(None, "journal_mode", "WAL") {
            Err(e) if tries < 100 && e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            done => return done,
        }
    }
}

/// Brings the file up to date inside the caller's transaction, which holds the write lock.
pub(super) fn upgrade(conn: &Connection, path: &Path, backups: &Path) -> Opened<()> {
    // Another window may have done it while this one waited for the lock.
    let found = version(conn)?;
    if found > CURRENT {
        return Err(Refused::Newer);
    }
    if found == CURRENT {
        return Ok(());
    }
    if found > 0 {
        // A second connection: a backup cannot run inside a transaction. It reads what is
        // committed, and the lock keeps that from changing.
        back_up(&read_only(path)?, backups, &format!("user-before-v{CURRENT}-"))?;
    }
    let before = if found > 0 { identities(conn)? } else { Vec::new() };
    for sql in &MIGRATIONS[found as usize..] {
        use rusqlite::fallible_iterator::FallibleIterator;
        let mut batch = Batch::new(conn, sql);
        while let Some(mut statement) = batch.next()? {
            point("upgrade");
            statement.execute([])?;
        }
    }
    if found > 0 && identities(conn)? != before {
        return Err(Refused::Other("Upgrading the file did not keep every copy.".into()));
    }
    if !references_hold(conn)? {
        return Err(Refused::Other("Upgrading the file broke a reference.".into()));
    }
    conn.pragma_update(None, "user_version", CURRENT)?;
    point("upgrade");
    Ok(())
}

/// Every copy's identity. Characters had no uid in version 1, so theirs is left out.
fn identities(conn: &Connection) -> rusqlite::Result<Vec<(String, i64, String)>> {
    let mut stmt = conn.prepare(
        "SELECT 'weapon', uid, weapon_id FROM owned_weapons UNION ALL SELECT 'summon', uid, summon_id FROM owned_summons
         UNION ALL SELECT 'character', 0, character_id FROM owned_characters ORDER BY 1, 2, 3",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    rows.collect()
}

/// Whether every reference finds its row. `integrity_check` doesn't look at that.
fn references_hold(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(!conn.prepare("PRAGMA foreign_key_check")?.exists([])?)
}

/// Rows in every table, to compare a backup with its source.
fn contents(conn: &Connection) -> rusqlite::Result<Vec<(String, i64)>> {
    let mut stmt = conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")?;
    let names = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = vec![("user_version".to_string(), version(conn)?)];
    for name in names {
        let rows = conn.query_row(&format!("SELECT COUNT(*) FROM \"{name}\""), [], |r| r.get(0))?;
        out.push((name, rows));
    }
    Ok(out)
}

/// Writes a checked copy into `dir`. The caller holds the write lock on another connection,
/// so nothing changes between the copy and the comparison. It gets its final name only once it is known to be good.
/// A plain file copy would miss edits still in the write-ahead log.
fn back_up(conn: &Connection, dir: &Path, prefix: &str) -> Opened<()> {
    std::fs::create_dir_all(dir)?;
    let stamp: String = conn.query_row("SELECT replace(strftime('%Y%m%d-%H%M%f', 'now'), '.', '')", [], |r| r.get(0))?;
    let name = format!("{prefix}{stamp}-{}.sqlite", std::process::id());
    let (part, done) = (dir.join(format!("{name}.part")), dir.join(name));
    let write = || -> Opened<()> {
        conn.execute("VACUUM INTO ?1", [part.to_string_lossy()])?;
        std::fs::OpenOptions::new().write(true).open(&part)?.sync_all()?;
        let copy = read_only(&part)?;
        let health: String = copy.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
        if health != "ok" || !references_hold(&copy)? || contents(&copy)? != contents(conn)? {
            return Err(Refused::Other("The backup differs from the original.".into()));
        }
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, &done)?;
    Ok(())
}

/// Keeps the newest routine backups, and clears copies an interrupted backup left behind.
fn prune(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut routine = Vec::new();
    for path in entries.flatten().map(|e| e.path()) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if name.starts_with("user-") && name.ends_with(".sqlite.part") {
            let old = path.metadata().and_then(|m| m.modified()).is_ok_and(|t| {
                SystemTime::now().duration_since(t).is_ok_and(|age| age > Duration::from_secs(3600))
            });
            if old {
                let _ = std::fs::remove_file(path);
            }
        } else if name.starts_with("user-edit-") && name.ends_with(".sqlite") {
            routine.push(path);
        }
    }
    routine.sort();
    for path in routine.iter().rev().skip(KEEP) {
        let _ = std::fs::remove_file(path);
    }
}

/// A place where the tests can stop the process. Nothing in the app.
#[cfg(not(test))]
pub(super) fn point(_: &str) {}
#[cfg(test)]
pub(super) use super::tests::point;
