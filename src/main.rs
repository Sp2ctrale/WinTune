#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use wintune::ui::{native_options, WinTuneApp};

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "WinTune",
        native_options(),
        Box::new(|cc| Ok(Box::new(WinTuneApp::new(cc)))),
    )
}
