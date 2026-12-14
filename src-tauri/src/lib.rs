use std::sync::Mutex;

use siero_core::{Database, Status};
use tauri::{Manager, State, WebviewWindow};

struct AppState {
    db: Mutex<Database>,
    /// Which OS material sits behind the window: "mica", "acrylic", "vibrancy" or "none".
    material: &'static str,
}

#[tauri::command]
fn status(state: State<'_, AppState>) -> Result<Status, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.status().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_material(state: State<'_, AppState>) -> &'static str {
    state.material
}

/// Puts the OS blur behind the window. The interface falls back to an opaque
/// background when nothing could be applied.
fn apply_material(window: &WebviewWindow) -> &'static str {
    #[cfg(target_os = "windows")]
    {
        use window_vibrancy::{apply_acrylic, apply_mica};
        if apply_mica(window, Some(true)).is_ok() {
            return "mica";
        }
        if apply_acrylic(window, Some((14, 16, 22, 200))).is_ok() {
            return "acrylic";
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

/// Development only: copies a freshly built pack from `pipeline/out/` over the
/// installed one, so `npm run tauri dev` always runs on the latest local data.
#[cfg(debug_assertions)]
fn install_dev_pack(data_dir: &std::path::Path) -> std::io::Result<()> {
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pipeline/out")
        .join(siero_core::db::GAME_FILE);
    let installed = data_dir.join(siero_core::db::GAME_FILE);
    let Ok(built_meta) = std::fs::metadata(&built) else {
        return Ok(());
    };
    let stale = match std::fs::metadata(&installed) {
        Ok(m) => m.modified()? < built_meta.modified()?,
        Err(_) => true,
    };
    if stale {
        std::fs::create_dir_all(data_dir)?;
        std::fs::copy(&built, &installed)?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            #[cfg(debug_assertions)]
            install_dev_pack(&data_dir)?;
            let db = Database::open(&data_dir)?;

            let window = app
                .get_webview_window("main")
                .expect("main window is declared in tauri.conf.json");
            let material = apply_material(&window);

            app.manage(AppState {
                db: Mutex::new(db),
                material,
            });

            // Shown only once the material is on, so the window never flashes.
            window.show()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![status, window_material])
        .run(tauri::generate_context!())
        .expect("error while running SIERO");
}
