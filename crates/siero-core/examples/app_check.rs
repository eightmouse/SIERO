//! Runs the app's team command on a given data folder (e.g. the installed app's), to
//! check the pack it really uses. Usage: cargo run --example app_check -- <dir> <raid>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let db = siero_core::Database::open(std::path::Path::new(&a[1])).expect("open");
    match db.proven_teams(&a[2], 3) {
        Ok(t) => println!("ok: {} teams, first {:?} ({})", t.len(), t.first().map(|t| &t.title), t.first().map(|t| t.element.as_str()).unwrap_or("")),
        Err(e) => println!("ERROR: {e}"),
    }
}
