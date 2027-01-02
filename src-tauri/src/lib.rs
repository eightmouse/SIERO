mod feedback;
mod import;
mod inventory;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use siero_core::inventory::{Items, Store};
use siero_core::{Database, ItemInfo, Raid, Status};
use siero_core::composition::{assumptions::Rules, desktop, personal::{automatic, reply::Reply}, Plan};
use tauri::http::{Request, Response, StatusCode};
use tauri::{Manager, State, UriSchemeContext, WebviewWindow};

struct AppState {
    preview: Option<Vec<serde_json::Value>>,
    db: Mutex<Database>,
    /// Apart from the pack, so an edit never waits for a team being built.
    inventory: Mutex<Store>,
    /// Reads screenshots. Not in every build.
    recognizer: import::Recognizer,
    feedback: feedback::Feedback,
    mechanics: Option<String>,
    /// Rules for teams from the player's own Inventory, read from the pack once.
    rules: OnceLock<Rules>,
    /// Weapon pictures filed under another number than their catalog ID.
    pictures: std::collections::BTreeMap<String, String>,
    /// Set only in a private review build.
    review: Option<serde_json::Value>,
    /// Which OS material sits behind the window: "mica", "acrylic", "vibrancy" or "none".
    material: &'static str,
}

fn mechanics(state: &AppState) -> Result<&str, String> {
    state.mechanics.as_deref().ok_or_else(|| "No matching mechanics data installed. Rebuild the game pack.".into())
}

#[tauri::command]
async fn encounter_profiles(state: State<'_, AppState>) -> Result<std::collections::BTreeMap<String, desktop::Profile>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut profiles = desktop::profiles(db.game(), mechanics(&state)?)?;
    if let Some(bundle) = &state.preview {
        // The test inventories were made for some raids only.
        profiles.retain(|id, _| bundle.iter().any(|v| v["request"]["raid"] == id.as_str()));
        for profile in profiles.values_mut() {
            profile.inventory_label = Some(desktop::TEST_LABEL);
        }
    }
    Ok(profiles)
}

/// Reads the rules on first use. The lock on the pack is not held while a team is being built.
fn rules(state: &AppState) -> Result<&Rules, String> {
    if state.rules.get().is_none() {
        let db = state.db.lock().map_err(|e| e.to_string())?;
        if state.rules.get().is_none() {
            let _ = state.rules.set(Rules::load(db.game()).map_err(|e| e.to_string())?);
        }
    }
    state.rules.get().ok_or_else(|| "The rules couldn't be read.".into())
}

/// The classes, class skills, support summons and weapon skills the player can state.
#[tauri::command]
async fn team_choices(state: State<'_, AppState>) -> Result<automatic::Choices, String> {
    Ok(automatic::choices(rules(&state)?))
}

/// A team from the registered Inventory. A refusal is a normal answer, and nothing is filled in.
#[tauri::command]
async fn inventory_team(state: State<'_, AppState>, wish: automatic::Wish) -> Result<Reply, String> {
    let rules = rules(&state)?;
    // Edits stay possible while the team is being built.
    let (snapshot, ownership) = inventory::with(&state, |store| {
        match &wish.class_equipment {
            Some(siero_core::class_equipment::Selection::Automatic {} | siero_core::class_equipment::Selection::Specific { .. }) =>
                store.snapshot_with_class_equipment(),
            _ => Ok((store.snapshot()?, Default::default())),
        }
    }).map_err(|e| e.to_string())?;
    automatic::recommend_with_ownership(rules, &snapshot, &wish, &ownership)
        .map(|answer| Reply::new(rules, answer)).map_err(|e| e.to_string())
}

/// Whether this build may answer from the sample collection: private review builds, the pinned
/// qualification and development. The player's own SIERO never does.
fn sample_allowed(state: &AppState) -> bool {
    cfg!(debug_assertions) || state.review.is_some() || state.preview.is_some()
}

/// A team from the sample collection, for review and regression tests.
#[tauri::command]
async fn build_team(state: State<'_, AppState>, raid: String, plan: Plan) -> Result<desktop::Recommendation, String> {
    if !sample_allowed(&state) { return Err("Sample teams are only in review builds.".into()); }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    match &state.preview {
        Some(bundle) => desktop::preview(db.game(), bundle, &raid, plan),
        None => desktop::recommend(db.game(), mechanics(&state)?, &raid, plan),
    }
}

#[tauri::command]
fn status(state: State<'_, AppState>) -> Result<Status, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let inventory = state.inventory.lock().map_err(|e| e.to_string())?;
    db.status(&inventory).map_err(|e| e.to_string())
}

#[tauri::command]
fn raids(state: State<'_, AppState>) -> Result<Vec<Raid>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.raids().map_err(|e| e.to_string())
}

/// What a private review build carries: its source, data state and artwork.
#[tauri::command]
fn review(state: State<'_, AppState>) -> Option<serde_json::Value> {
    state.review.clone()
}

/// Name, element, type and where to get one weapon, summon or character (for tooltips).
#[tauri::command]
fn item_info(state: State<'_, AppState>, kind: String, id: String) -> Result<Option<ItemInfo>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.item_info(&kind, &id).map_err(|e| e.to_string())
}

/// Enmity skills the equipped weapons list for this element, for Details.
#[tauri::command]
fn enmity_skills(state: State<'_, AppState>, weapons: Vec<String>, element: String) -> Result<Vec<siero_core::ConditionalSkill>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.enmity_skills(&weapons, &element).map_err(|e| e.to_string())
}

/// The raid's needs a party covers and misses, for rechecking after a swap.
#[tauri::command]
fn team_needs(state: State<'_, AppState>, raid: String, characters: Vec<String>, mc_skills: Vec<String>) -> Result<(Vec<String>, Vec<String>), String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.team_needs(&raid, &characters, &mc_skills).map_err(|e| e.to_string())
}

/// Every SSR character and summon, for the favourites pickers.
#[tauri::command]
fn catalog(state: State<'_, AppState>) -> Result<siero_core::Catalog, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.catalog().map_err(|e| e.to_string())
}

/// The raid's proven teams for the (sample) collection, best first.
#[tauri::command]
fn proven_teams(state: State<'_, AppState>, raid: String) -> Result<Vec<siero_core::proven::ProvenTeam>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.proven_teams(&raid, 3).map_err(|e| e.to_string())
}

/// Pages SIERO may open in the user's browser. Anything else is refused.
const LINK_PREFIXES: &[&str] = &[
    "https://github.com/eightmouse/SIERO",
    "https://ko-fi.com/eightmouse",
    "https://gbf.wiki/",
];

/// Opens one of SIERO's own pages (repo, bug report, Ko-fi, credits) in the default browser.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    let allowed = LINK_PREFIXES.iter().any(|p| url.starts_with(p))
        && !url.chars().any(|c| c.is_control() || c == '"' || c == ' ');
    if !allowed {
        return Err("link not allowed".into());
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (verb, target) = (wide("open"), wide(&url));
        let r = unsafe {
            ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
        };
        if (r as isize) <= 32 {
            return Err("could not open the browser".into());
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(opener).arg(&url).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn window_material(state: State<'_, AppState>) -> &'static str {
    state.material
}

/// Suits the OS blur to the look. On Windows 11 the acrylic ignores any tint
/// colour and follows the window's light/dark theme instead, so the theme is set
/// too: without it a dark-mode Windows gives the light Glass look a grey blur.
#[tauri::command]
fn window_tint(window: WebviewWindow, state: State<'_, AppState>, dark: bool) {
    let _ = window.set_theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }));
    #[cfg(target_os = "windows")]
    if state.material == "acrylic" {
        let tint = if dark { (10, 16, 30, 160) } else { (255, 255, 255, 205) };
        let _ = window_vibrancy::apply_acrylic(&window, Some(tint));
    }
    let _ = (window, state, dark);
}

/// Puts the OS blur behind the window. Acrylic comes first because it blurs the
/// desktop itself, which is what the glass looks are built on. The interface
/// falls back to an opaque background when nothing could be applied.
fn apply_material(window: &WebviewWindow) -> &'static str {
    #[cfg(target_os = "windows")]
    {
        use window_vibrancy::{apply_acrylic, apply_mica};
        if apply_acrylic(window, Some((16, 20, 28, 40))).is_ok() {
            return "acrylic";
        }
        if apply_mica(window, None).is_ok() {
            return "mica";
        }
    }
    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::{apply_vibrancy, NSVisualEffectMaterial};
        if apply_vibrancy(window, NSVisualEffectMaterial::UnderWindowBackground, None, None)
            .is_ok()
        {
            return "vibrancy";
        }
    }
    let _ = window;
    "none"
}

/// Keeps the window at 16:9 while it is resized by dragging an edge or corner,
/// so the interface always fills it the same way.
#[cfg(target_os = "windows")]
mod ratio {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WMSZ_BOTTOM, WMSZ_LEFT, WMSZ_RIGHT, WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT, WM_SIZING,
    };

    unsafe extern "system" fn proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if msg == WM_SIZING {
            // SAFETY: for WM_SIZING, lparam points at the window rectangle being dragged.
            let r = unsafe { &mut *(lparam as *mut RECT) };
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            match wparam as u32 {
                WMSZ_TOP | WMSZ_BOTTOM => r.right = r.left + h * 16 / 9,
                WMSZ_TOPLEFT | WMSZ_TOPRIGHT => r.top = r.bottom - w * 9 / 16,
                WMSZ_LEFT | WMSZ_RIGHT | _ => r.bottom = r.top + w * 9 / 16,
            }
            return 1;
        }
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    pub fn lock(window: &tauri::WebviewWindow) {
        if let Ok(hwnd) = window.hwnd() {
            // SAFETY: the window outlives the subclass; it is removed with the window.
            unsafe { SetWindowSubclass(hwnd.0 as HWND, Some(proc), 1, 0) };
        }
    }
}

/// The folder the running executable sits in.
fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Puts the bundled data pack in place, every start. The pack holds only game data
/// (the player's own data is in a separate file), so the app always runs on the pack
/// it was built with: no deciding by timestamps, no stale pack after a rebuild.
fn install_pack_from(built: &Path, data_dir: &Path) -> std::io::Result<()> {
    if !built.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(data_dir)?;
    // if the copy fails (another SIERO window holding the file), start on the installed one
    if let Err(e) = std::fs::copy(built, data_dir.join(siero_core::db::GAME_FILE)) {
        eprintln!("data pack not refreshed: {e}");
    }
    Ok(())
}

/// Where art is looked up, in order. A folder named `art` next to the
/// executable wins (portable builds), then the installed art pack in app data.
/// Development builds also read the local design folder, which is never committed.
fn art_dirs(data_dir: Option<PathBuf>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = exe_dir() {
        dirs.push(d.join("art"));
    }
    if let Some(d) = data_dir {
        dirs.push(d.join("art"));
    }
    #[cfg(debug_assertions)]
    dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../design/art"));
    dirs
}

/// Where the screenshot recognizer is looked up: beside the executable, and in development
/// builds also where `recognizer/package.py` puts it.
fn recognizer_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<_> = exe_dir().map(|d| d.join("recognizer")).into_iter().collect();
    #[cfg(debug_assertions)]
    dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out/recognizer-package"));
    dirs
}

/// Decodes %XX escapes in a URL path segment.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn mime_for(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

/// The file an item's weapon art is under when the source numbers the picture differently.
fn aliased(name: &str, pictures: &std::collections::BTreeMap<String, String>) -> Option<String> {
    let id = name.strip_prefix("weapon_b_")?.strip_suffix(".png")?;
    Some(format!("weapon_b_{}.png", pictures.get(id)?))
}

/// Serves `art://<file>` from the art folders. Only plain file names are
/// accepted, so a request can never reach outside those folders.
fn serve_art<R: tauri::Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let name = percent_decode(request.uri().path().trim_start_matches('/'));
    // Plain file names only (some wiki names carry an apostrophe or a comma), never a path.
    let safe = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '\'' | '!' | ',' | '(' | ')'))
        && !name.contains("..");
    if safe {
        let data_dir = ctx.app_handle().path().app_data_dir().ok();
        // A picture under the item's own ID wins; the alias only fills a gap.
        let other = ctx.app_handle().try_state::<AppState>().and_then(|state| aliased(&name, &state.pictures));
        let dirs = art_dirs(data_dir);
        for file in std::iter::once(&name).chain(&other).flat_map(|file| dirs.iter().map(move |dir| dir.join(file))) {
            if let Ok(bytes) = std::fs::read(file) {
                return Response::builder()
                    .header("Content-Type", mime_for(&name))
                    .header("Cache-Control", "max-age=31536000, immutable")
                    // lets the interface measure art (e.g. a portrait's first visible row)
                    .header("Access-Control-Allow-Origin", "*")
                    .body(Cow::Owned(bytes))
                    .expect("valid response");
            }
        }
    }
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(Cow::Borrowed(&[][..]))
        .expect("valid response")
}

fn verified(path: &Path, digest: &str) -> std::io::Result<Vec<u8>> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path)?;
    let actual: String = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    if actual != digest {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "P4 qualification digest mismatch"));
    }
    Ok(bytes)
}

fn qualification(dir: &Path) -> Result<(Database, Vec<serde_json::Value>), Box<dyn std::error::Error>> {
    let pack = dir.join("game.sqlite");
    verified(&pack, "f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6")?;
    let profiles = verified(&dir.join("profiles.json"), "dbc408f95bc559b793fe3a5ab020a4b33ff53f6f89c0cfeb2df29d0ee420a217")?;
    Ok((Database::preview(&pack)?, serde_json::from_slice(&profiles)?))
}

/// Reads `review.json` beside a private review build, which says what the build carries.
fn review_of(dir: &Path, pinned: bool) -> Option<serde_json::Value> {
    let mut info: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("review.json")).ok()?).ok()?;
    if pinned {
        info.as_object_mut()?.insert("data".into(), "pinned P4 qualification pack".into());
    }
    Some(info)
}

/// Where the Inventory and the pack are. The checks give a private review build a folder of their own, so they
/// never touch the player's. Every other build ignores it. A folder that isn't there, or that is anywhere near
/// the usual ones, stops the start: a mistyped value must not reach an Inventory.
fn data_dir(usual: PathBuf, review: bool, own: Option<std::ffi::OsString>) -> std::io::Result<PathBuf> {
    match own {
        Some(own) if review => {
            let own = PathBuf::from(own);
            let refuse = |why: &str| Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("SIERO_CHECK_DATA {why}")));
            if !own.is_absolute() || !own.is_dir() { return refuse("is not a folder"); }
            // The usual folder may not exist yet. The one with every app's data does.
            let (real, apps) = (own.canonicalize()?, usual.parent().unwrap_or(&usual).canonicalize()?);
            if real.starts_with(&apps) || apps.starts_with(&real) { return refuse("is where apps keep their data"); }
            Ok(own)
        }
        _ => Ok(usual),
    }
}

fn installed(data_dir: &Path) -> Result<Database, Box<dyn std::error::Error>> {
    #[cfg(debug_assertions)]
    install_pack_from(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out")
        .join(siero_core::db::GAME_FILE), data_dir)?;
    if let Some(dir) = exe_dir() {
        install_pack_from(&dir.join(siero_core::db::GAME_FILE), data_dir)?;
    }
    Ok(Database::open(data_dir)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_review_build_takes_another_data_folder() {
        let base = std::env::temp_dir().join(format!("siero-folders-{}", std::process::id()));
        let (apps, own) = (base.join("apps"), base.join("own"));
        let usual = apps.join("app.siero.desktop.review");
        for dir in [&own, &usual, &apps.join("app.siero.desktop")] { std::fs::create_dir_all(dir).unwrap(); }
        assert_eq!(data_dir(usual.clone(), true, None).unwrap(), usual);
        assert_eq!(data_dir(usual.clone(), true, Some(own.clone().into())).unwrap(), own);
        assert_eq!(data_dir(usual.clone(), false, Some(own.clone().into())).unwrap(), usual);
        // Falling back to the usual folder would let a check write into it.
        assert!(data_dir(usual.clone(), true, Some(own.join("siero-not-there").into())).is_err());
        assert!(data_dir(usual.clone(), true, Some("relative".into())).is_err());
        // The player's folder, the review build's own, the ones around them, and the same by another way.
        for near in [apps.join("app.siero.desktop"), usual.clone(), apps.clone(), base.clone(), own.join("..").join("apps")] {
            assert!(data_dir(usual.clone(), true, Some(near.into())).is_err());
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn review_note_names_the_pack_in_use() {
        let dir = std::env::temp_dir().join(format!("siero-review-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(review_of(&dir, false).is_none());
        std::fs::write(dir.join("review.json"), r#"{"label":"x","data":"development"}"#).unwrap();
        assert_eq!(review_of(&dir, false).unwrap()["data"], "development");
        assert_eq!(review_of(&dir, true).unwrap()["data"], "pinned P4 qualification pack");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_weapon_art_follows_a_picture_alias() {
        let pictures = [("1040019500".to_string(), "1040008000".to_string())].into();
        assert_eq!(aliased("weapon_b_1040019500.png", &pictures).as_deref(), Some("weapon_b_1040008000.png"));
        assert_eq!(aliased("weapon_b_1040008000.png", &pictures), None);
        assert_eq!(aliased("summon_b_1040019500.png", &pictures), None);
    }

    #[test]
    fn rejects_wrong_preview_digest() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert_eq!(verified(&path, "wrong").unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    #[ignore = "requires the pinned offline candidate in SIERO_QUALIFICATION_DIR"]
    fn qualification_profiles() {
        let dir = PathBuf::from(std::env::var_os("SIERO_QUALIFICATION_DIR").unwrap());
        let (db, bundle) = qualification(&dir).unwrap();
        assert!(db.game().is_readonly("main").unwrap());
        let facts: String = db.game().query_row("SELECT value FROM meta WHERE key='composition'", [],
            |row| row.get(0)).unwrap();
        let mut profiles = desktop::profiles(db.game(), &facts).unwrap();
        profiles.retain(|id, _| bundle.iter().any(|v| v["request"]["raid"] == id.as_str()));
        assert_eq!(profiles.len(), 7);
        assert_eq!(bundle.len(), 14);
        for raid in profiles.keys() {
            for plan in [Plan::Auto, Plan::Charge, Plan::Normal] {
                let result = desktop::preview(db.game(), &bundle, raid, plan).unwrap();
                assert_eq!(&result.build.raid_id, raid);
                assert!(result.build.selections.weapons.iter().all(|w| w.copy_uid.is_some()));
            }
        }
        assert!(desktop::preview(db.game(), &bundle, "tiamat-impossible", Plan::Auto).is_err());
        assert!(desktop::preview(db.game(), &[], "atum-impossible", Plan::Auto).is_err());
        // Exercise the actual command adapter with an in-memory copy only.
        let raid = "atum-impossible";
        let mut sparse = bundle.iter().find(|v| v["request"]["raid"] == raid
            && v["request"]["ca"] == true).unwrap().clone();
        let front = sparse["request"]["inventory"]["front"].as_object_mut().unwrap();
        while front.len() > 2 {
            let id = front.keys().next().unwrap().clone();
            front.remove(&id);
        }
        let decline = desktop::preview(db.game(), &[sparse], raid, Plan::Auto);
        assert!(matches!(decline, Err(message) if message.contains("Fewer than three")));
        assert!(desktop::preview(db.game(), &bundle, raid, Plan::Auto).is_ok());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .register_uri_scheme_protocol("art", serve_art)
        .setup(|app| {
            // The pack comes first: if it cannot be opened, the player file is not touched.
            let (db, preview, inventory, data) = match std::env::var_os("SIERO_QUALIFICATION_DIR") {
                Some(dir) => {
                    let (db, profiles) = qualification(Path::new(&dir))?;
                    let inventory = Store::temporary(Items::load(db.game())?)?;
                    (db, Some(profiles), inventory, None)
                }
                None => {
                    let review = exe_dir().is_some_and(|dir| review_of(&dir, false).is_some());
                    let dir = data_dir(app.path().app_data_dir()?, review, std::env::var_os("SIERO_CHECK_DATA"))?;
                    let db = installed(&dir)?;
                    let inventory = Store::open(&dir, Items::load(db.game())?);
                    (db, None, inventory, Some(dir))
                }
            };

            let window = app
                .get_webview_window("main")
                .expect("main window is declared in tauri.conf.json");
            let material = apply_material(&window);
            #[cfg(target_os = "windows")]
            ratio::lock(&window);

            let mechanics = db.game().query_row("SELECT value FROM meta WHERE key='composition'", [],
                |row| row.get::<_, String>(0)).ok();
            // Existing development packs predate embedded composition facts.
            #[cfg(debug_assertions)]
            let mechanics = mechanics.or_else(|| std::fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../pipeline/out/composition.json")).ok());
            let pictures = siero_core::raid_states::weapon_pictures(db.game());
            let review = exe_dir().and_then(|dir| review_of(&dir, preview.is_some()));
            let recognizer = import::Recognizer::new(recognizer_dirs());
            app.manage(AppState {
                feedback: feedback::Feedback::new(data.as_deref(), recognizer.folder()),
                preview,
                pictures,
                review,
                mechanics,
                rules: OnceLock::new(),
                db: Mutex::new(db),
                inventory: Mutex::new(inventory),
                recognizer,
                material,
            });

            // Shown only once the material is on, so the window never flashes.
            window.show()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![status, raids, review, item_info, enmity_skills, catalog, proven_teams, team_needs, encounter_profiles, build_team, team_choices, inventory_team, window_material, window_tint, open_link,
            inventory::inventory_catalog, inventory::inventory_list, inventory::inventory_add,
            inventory::inventory_update, inventory::inventory_update_weapon_skill_levels, inventory::inventory_remove, inventory::inventory_restore,
            inventory::account_read, inventory::account_take_over, inventory::account_set_unlocks,
            inventory::account_set_sub_aura_slots, inventory::account_set_weapon_skill, inventory::account_set_class_equipment,
            import::import_available, import::import_read, import::import_fields, import::import_close, import::inventory_import,
            feedback::import_feedback])
        .run(tauri::generate_context!())
        .expect("error while running SIERO");
}
