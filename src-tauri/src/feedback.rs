//! Items the player identified by hand, kept to improve the recognizer. See `docs/screenshot-import.md`.
//!
//! Each one is a cut-out of that item and a note, in a folder of their own beside the Inventory.
//! They stay on this computer, nothing in SIERO reads them, and an import never depends on them.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::ipc::{InvokeBody, Request};
use tauri::State;

use crate::AppState;

/// About 50 MB at most: a cut-out is far smaller than its limit.
const MAX_ITEMS: usize = 500;
const MAX_CUT: usize = 1024 * 1024;
const MAX_NOTE: usize = 64 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

pub struct Feedback {
    /// None when this run keeps nothing, as with the pinned qualification data.
    folder: Option<PathBuf>,
    /// Which frozen recognizer made the suggestions.
    recognizer: Option<String>,
}

impl Feedback {
    pub fn new(data_dir: Option<&Path>, recognizer: Option<&Path>) -> Self {
        let freeze = recognizer.and_then(|r| fs::read(r.join("root/pipeline/out/recognizer/freeze.json")).ok());
        Feedback { folder: data_dir.map(|d| d.join("recognition-feedback")), recognizer: freeze.map(|f| hex(&f)) }
    }

    /// The length of the note in four bytes, lowest first, the note, then the cut-out as PNG.
    /// The same place on the same picture is kept once, with the last answer.
    fn keep(&self, data: &[u8]) -> Option<()> {
        let folder = self.folder.as_ref()?;
        let (size, rest) = data.split_first_chunk::<4>()?;
        let size = u32::from_le_bytes(*size) as usize;
        if size > MAX_NOTE || size > rest.len() {
            return None;
        }
        let (note, cut) = rest.split_at(size);
        if cut.len() > MAX_CUT || !cut.starts_with(PNG) {
            return None;
        }
        let mut note: Value = serde_json::from_slice(note).ok()?;
        let (picture, item) = (note["picture"].as_str()?, note["item"]["item_id"].as_str()?);
        if picture.is_empty() || item.is_empty() || !note["x"].is_number() || !note["y"].is_number() {
            return None;
        }
        let name = &hex(format!("{picture} {} {}", note["x"], note["y"]).as_bytes())[..20];
        note["format"] = json!(1);
        note["recognizer"] = json!(self.recognizer);
        note["cut_sha256"] = json!(hex(cut));
        note["kept_at"] = json!(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs());

        fs::create_dir_all(folder).ok()?;
        let place = |end: &str| folder.join(format!("{name}.{end}"));
        let kept = fs::read_dir(folder).ok()?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")).count();
        if kept >= MAX_ITEMS && !place("json").exists() {
            return None;
        }
        // The note comes last: a cut-out without one is not used.
        fs::write(place("png"), cut).ok()?;
        fs::write(place("tmp"), serde_json::to_vec_pretty(&note).ok()?).ok()?;
        fs::rename(place("tmp"), place("json")).ok()
    }
}

fn hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Keeps one item the player identified. Whether it was kept; the import goes on either way.
#[tauri::command]
pub async fn import_feedback(state: State<'_, AppState>, request: Request<'_>) -> Result<bool, ()> {
    Ok(match request.body() {
        InvokeBody::Raw(data) => state.feedback.keep(data).is_some(),
        InvokeBody::Json(_) => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed(note: &Value, cut: &[u8]) -> Vec<u8> {
        let note = note.to_string();
        [&(note.len() as u32).to_le_bytes(), note.as_bytes(), cut].concat()
    }

    #[test]
    fn an_identified_item_is_kept_once_with_its_last_answer() {
        let dir = std::env::temp_dir().join(format!("siero-feedback-{}", std::process::id()));
        let feedback = Feedback::new(Some(&dir), None);
        let folder = dir.join("recognition-feedback");
        let note = |item: &str| json!({ "picture": "abc", "x": 10.5, "y": 20, "item": { "kind": "weapon", "item_id": item }, "context": { "status": "suggest" } });
        let cut = [PNG, b"first"].concat();
        feedback.keep(&packed(&note("1"), &cut)).unwrap();
        feedback.keep(&packed(&note("2"), &cut)).unwrap();
        let files: Vec<_> = fs::read_dir(&folder).unwrap().flatten().map(|f| f.path()).collect();
        assert_eq!(files.len(), 2, "one cut-out and one note: {files:?}");
        let kept: Value = serde_json::from_slice(&fs::read(files.iter().find(|f| f.extension().unwrap() == "json").unwrap()).unwrap()).unwrap();
        assert_eq!((&kept["item"]["item_id"], &kept["context"]["status"], &kept["cut_sha256"]), (&json!("2"), &json!("suggest"), &json!(hex(&cut))));
        // Nothing else gets in, and no name from the note reaches the disk.
        assert!(feedback.keep(&packed(&note("1"), b"not a picture")).is_none());
        assert!(feedback.keep(&packed(&json!({ "picture": "../x", "x": 1, "y": 1 }), &cut)).is_none());
        assert!(feedback.keep(&[255, 255, 255, 255, 1]).is_none());
        assert!(feedback.keep(&[]).is_none());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        assert!(Feedback::new(None, None).keep(&packed(&note("1"), &cut)).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
