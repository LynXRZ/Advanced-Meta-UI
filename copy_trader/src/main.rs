#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    let start_minimized = std::env::args().skip(1).any(|a| a == "--start-minimized");
    copy_trader::gui::run_gui(start_minimized)
}
