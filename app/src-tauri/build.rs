fn main() {
    // Naming the commands makes each one need a permission (allow-check-accessibility, allow-open-player). Without this
    // list any window of the program could call them, the test player's included, where a course's own code runs.
    let commands = tauri_build::AppManifest::new().commands(&["check_accessibility", "open_player"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands)).expect("the program's build settings are wrong");
}
