// The program's Rust side: the main window, the test player's window, and two commands. Opening and checking a package
// happens in the web page (../src, using ../../core), so the same code runs in the program, in the command line and in
// the tests. One command is the accessibility check, because the suite's accessibility engine (openstage-a11y, in
// openstage-core) is Rust; the page sends it the package's pages and documents and gets the A11Y-1 report back (a11y.rs).
// The other opens the test player, where a course's own code runs, in a window kept apart from this one (player.rs).
// build.rs lists both commands, so a window may call one only if a capability says so, and only the main window's does.

mod a11y;
mod player;

use tauri::Manager;

/// The most the page may send in one message, so a mistaken or hostile page cannot ask for unbounded memory.
const MAX_MESSAGE: usize = 512 * 1024 * 1024;

#[tauri::command]
fn check_accessibility(request: tauri::ipc::Request<'_>) -> Result<a11y::PackageCheck, String> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err("The accessibility check expects the package's files as bytes.".into());
    };
    if body.len() > MAX_MESSAGE {
        return Err("The package's pages and documents are too large to check at once.".into());
    }
    let (name, root, files) = a11y::unpack_message(body)?;
    Ok(a11y::check_package(&name, &root, &files))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(player::PlayerState::default())
        .register_asynchronous_uri_scheme_protocol(player::SCHEME, player::serve)
        .invoke_handler(tauri::generate_handler![check_accessibility, player::open_player])
        // The test player belongs to the main window, and closes with it.
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                player::close_players(window.app_handle());
            }
        })
        .run(tauri::generate_context!())
        .expect("OpenStage Package Doctor could not start");
}
