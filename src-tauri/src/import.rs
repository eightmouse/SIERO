//! Reading screenshots with the recognizer beside the executable. See `docs/screenshot-import.md`.
//!
//! The recognizer is a separate program. Pictures and answers pass through its standard input and
//! output, so nothing here is written to disk and nothing leaves the computer. Only the cut-outs of
//! items the player identified are kept, by `feedback.rs`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use siero_core::inventory::{self, Entry, Imported, Kind, Reading};
use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use crate::AppState;

const MAX_BYTES: usize = 32 * 1024 * 1024;
/// A page takes a few seconds, and the first one also waits for the start.
const PATIENCE: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Error {
    /// This build has no recognizer.
    NotAvailable,
    NotAPicture,
    TooLarge,
    /// This picture could not be read. The next one starts afresh.
    Failed,
}

/// One item found on a picture. `x` to `height` are in the picture's own pixels.
#[derive(Debug, Serialize)]
pub struct Cell {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    #[serde(rename = "match")]
    found: Match,
    candidates: Vec<Candidate>,
    fields: Option<Reading>,
    raw: Value,
    /// Why it was matched or not, for `import_feedback`. Nothing else uses it.
    context: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Match {
    /// One item, still to be confirmed.
    Matched,
    Review,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Candidate {
    kind: Kind,
    item_id: String,
}

#[derive(Debug, Serialize)]
pub struct Page {
    outcome: String,
    item_width: Option<f64>,
    cells: Vec<Cell>,
}

type Shared = Arc<Mutex<Child>>;

/// A panic elsewhere leaves nothing half done here: at worst the program is started again.
fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The running program. Dropping it ends it.
struct Helper {
    child: Shared,
    input: Option<ChildStdin>,
    answers: Receiver<String>,
}

impl Helper {
    fn start(folder: &Path) -> std::io::Result<Self> {
        let mut command = Command::new(folder.join("python").join("python.exe"));
        command.arg("-B").arg(folder.join("serve.py")).current_dir(folder)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let input = child.stdin.take();
        let output = child.stdout.take().expect("the output is piped");
        let (send, answers) = channel();
        // Ends with the program, whose output then closes.
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Helper { child: Arc::new(Mutex::new(child)), input, answers })
    }

    /// Nothing when the program ended, hung or answered with something else.
    fn ask(&mut self, request: &Value, data: &[u8]) -> Option<Value> {
        let input = self.input.as_mut()?;
        writeln!(input, "{request}").ok()?;
        input.write_all(data).ok()?;
        input.flush().ok()?;
        serde_json::from_str(&self.answers.recv_timeout(PATIENCE).ok()?).ok()
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        drop(self.input.take());
        let mut child = held(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub struct Recognizer {
    folder: Option<PathBuf>,
    /// Held while a picture is read.
    helper: Mutex<Option<Helper>>,
    /// The same program, so that closing doesn't wait for the picture.
    running: Mutex<Option<Shared>>,
}

impl Recognizer {
    /// Uses the first folder that holds a recognizer.
    pub fn new(folders: impl IntoIterator<Item = PathBuf>) -> Self {
        let folder = folders.into_iter().find(|f| f.join("serve.py").is_file() && f.join("python").join("python.exe").is_file());
        Recognizer { folder, helper: Mutex::new(None), running: Mutex::new(None) }
    }

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    fn ask(&self, request: &Value, data: &[u8]) -> Result<Value, Error> {
        let folder = self.folder.as_ref().ok_or(Error::NotAvailable)?;
        let mut slot = held(&self.helper);
        if slot.is_none() {
            let helper = Helper::start(folder).map_err(|_| Error::Failed)?;
            *held(&self.running) = Some(helper.child.clone());
            *slot = Some(helper);
        }
        let answer = slot.as_mut().and_then(|h| h.ask(request, data));
        let Some(answer) = answer else {
            *slot = None;
            return Err(Error::Failed);
        };
        match answer["error"].as_str() {
            None => Ok(answer),
            Some("not_a_picture") => Err(Error::NotAPicture),
            Some("too_large") => Err(Error::TooLarge),
            Some(_) => Err(Error::Failed),
        }
    }

    /// Ends the program at once. A picture being read fails.
    fn close(&self) {
        if let Some(child) = held(&self.running).take() {
            let _ = held(&child).kill();
        }
        *held(&self.helper) = None;
    }

    fn read(&self, picture: &[u8], item: &impl Fn(&str, &Value) -> Option<(Kind, Reading)>) -> Result<Page, Error> {
        if picture.len() > MAX_BYTES {
            return Err(Error::TooLarge);
        }
        let answer = self.ask(&json!({ "op": "read", "size": picture.len() }), picture)?;
        page(&answer, item).ok_or(Error::Failed)
    }
}

/// Puts an answer into the form the interface uses. An item this catalog doesn't have is not offered.
fn page(answer: &Value, item: &impl Fn(&str, &Value) -> Option<(Kind, Reading)>) -> Option<Page> {
    let cells = answer["cells"].as_array()?.iter().map(|c| {
        // The recognizer measures items on a scale of 280 by 160.
        let width = answer["item_width"].as_f64()?;
        let first = c["candidates"][0][0].as_str();
        let offered = |id: &str| item(id, &Value::Null).map(|(kind, _)| Candidate { kind, item_id: id.into() });
        // A match whose item this catalog lacks must not pass to the next suggestion.
        let matched = c["status"] == "preselect" && first.is_some_and(|id| offered(id).is_some());
        Some(Cell {
            x: c["x"].as_f64()?,
            y: c["y"].as_f64()?,
            width,
            height: width * 160.0 / 280.0,
            found: if matched { Match::Matched } else { Match::Review },
            candidates: c["candidates"].as_array()?.iter().filter_map(|x| offered(x[0].as_str()?)).collect(),
            fields: if matched { first.and_then(|id| item(id, &c["progression"])).map(|(_, r)| r) } else { None },
            raw: c["raw"].clone(),
            context: json!({ "outcome": answer["outcome"], "item_width": answer["item_width"], "status": c["status"], "reasons": c["reasons"],
                "candidates": c["candidates"], "element": c["element"], "progression_reasons": c["progression_reasons"] }),
        })
    }).collect::<Option<Vec<_>>>()?;
    Some(Page { outcome: answer["outcome"].as_str()?.into(), item_width: answer["item_width"].as_f64(), cells })
}

fn item(state: &AppState) -> impl Fn(&str, &Value) -> Option<(Kind, Reading)> + '_ {
    |id, fields| state.inventory.lock().ok()?.reading(id, fields)
}

/// Whether this build has the recognizer.
#[tauri::command]
pub fn import_available(state: State<'_, AppState>) -> bool {
    state.recognizer.folder.is_some()
}

/// Reads one picture, sent as raw bytes.
#[tauri::command]
pub async fn import_read(state: State<'_, AppState>, request: Request<'_>) -> Result<Page, Error> {
    match request.body() {
        InvokeBody::Raw(picture) => state.recognizer.read(picture, &item(&state)),
        InvokeBody::Json(_) => Err(Error::NotAPicture),
    }
}

/// What was read on a cell, checked for the item the player picked.
#[tauri::command]
pub async fn import_fields(state: State<'_, AppState>, raw: Value, item_id: String) -> Result<Reading, Error> {
    let answer = state.recognizer.ask(&json!({ "op": "fields", "raw": raw, "item": item_id }), &[])?;
    item(&state)(&item_id, &answer["fields"]).map(|(_, r)| r).ok_or(Error::Failed)
}

/// Ends the program and frees its memory, also in the middle of a picture.
#[tauri::command]
pub async fn import_close(state: State<'_, AppState>) -> Result<(), Error> {
    state.recognizer.close();
    Ok(())
}

/// Saves everything the player confirmed, or nothing.
#[tauri::command]
pub async fn inventory_import(state: State<'_, AppState>, entries: Value) -> inventory::Result<Imported> {
    let entries = Entry::list_from_json(&entries)?;
    crate::inventory::with(&state, |store| store.import(&entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(id: &str, fields: &Value) -> Option<(Kind, Reading)> {
        (id != "gone").then(|| (Kind::Weapon, inventory::reading(6, fields)))
    }

    #[test]
    fn a_page_offers_only_known_items_and_values_only_for_a_match() {
        let progression = json!({ "uncap": 4, "level": 150, "skill": 15, "partial": false, "states": { "uncap": "read" } });
        let cell = |status: &str, ids: &[&str]| json!({ "x": 10.0, "y": 20.0, "status": status, "raw": { "level": 150 }, "progression": progression,
            "candidates": ids.iter().map(|i| json!([i, 0.9, 12.0, "list"])).collect::<Vec<_>>() });
        let answer = json!({ "outcome": "list", "item_width": 140.0, "cells": [
            cell("preselect", &["a", "b"]), cell("suggest", &["a", "gone", "b"]), cell("preselect", &["gone", "b"]), cell("suggest", &[]) ] });
        let page = page(&answer, &known).unwrap();
        let ids = |n: usize| page.cells[n].candidates.iter().map(|c| c.item_id.as_str()).collect::<Vec<_>>();
        assert_eq!((page.cells[0].width, page.cells[0].height), (140.0, 80.0));
        assert_eq!((page.cells[0].found, ids(0)), (Match::Matched, vec!["a", "b"]));
        assert_eq!(page.cells[0].fields.as_ref().unwrap().changes["uncap"], 4);
        // The feedback says what was really suggested, items this catalog lacks included.
        assert_eq!((&page.cells[2].context["candidates"][0][0], &page.cells[2].context["status"]), (&json!("gone"), &json!("preselect")));
        assert_eq!((page.cells[1].found, ids(1)), (Match::Review, vec!["a", "b"]));
        // The next suggestion never takes the place of a match.
        assert_eq!((page.cells[2].found, ids(2)), (Match::Review, vec!["b"]));
        assert!(page.cells[1..].iter().all(|c| c.fields.is_none()));
        assert!(ids(3).is_empty());
        assert!(super::page(&json!({ "outcome": "list" }), &known).is_none());
    }

    #[test]
    fn a_build_without_the_recognizer_says_so() {
        let r = Recognizer::new([std::env::temp_dir().join("siero-no-recognizer")]);
        assert_eq!(r.read(b"x", &known).unwrap_err(), Error::NotAvailable);
        assert_eq!(serde_json::to_value(Error::NotAPicture).unwrap(), json!({ "code": "not_a_picture" }));
    }

    /// Needs a packaged recognizer in SIERO_RECOGNIZER and an already used page in SIERO_PAGE.
    #[test]
    #[ignore = "needs a packaged recognizer and a development page"]
    fn the_packaged_recognizer_reads_recovers_and_ends() {
        let r = Recognizer::new([PathBuf::from(std::env::var_os("SIERO_RECOGNIZER").unwrap())]);
        let picture = std::fs::read(std::env::var_os("SIERO_PAGE").unwrap()).unwrap();
        let first = r.read(&picture, &known).unwrap();
        assert!(first.cells.iter().any(|c| c.found == Match::Matched), "{}", first.outcome);
        assert_eq!(r.read(b"not a picture", &known).unwrap_err(), Error::NotAPicture);
        assert_eq!(r.read(&vec![0; MAX_BYTES + 1], &known).unwrap_err(), Error::TooLarge);
        // Killed from outside: that picture fails, and the next one starts a new program.
        held(&held(&r.helper).as_ref().unwrap().child).kill().unwrap();
        assert_eq!(r.read(&picture, &known).unwrap_err(), Error::Failed);
        let again = r.read(&picture, &known).unwrap();
        assert_eq!(serde_json::to_value(&again).unwrap(), serde_json::to_value(&first).unwrap());
        // Closing in the middle of a picture doesn't wait for it.
        std::thread::scope(|s| {
            let reading = s.spawn(|| r.read(&picture, &known).map(|_| ()));
            std::thread::sleep(Duration::from_millis(500));
            let start = std::time::Instant::now();
            r.close();
            assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
            assert_eq!(reading.join().unwrap(), Err(Error::Failed));
        });
        assert!(held(&r.helper).is_none());
        println!("{}: {} items, {} matched", first.outcome, first.cells.len(), first.cells.iter().filter(|c| c.found == Match::Matched).count());
    }
}
