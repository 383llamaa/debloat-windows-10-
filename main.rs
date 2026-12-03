#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backup;
mod logging;
mod optimization;
mod system;
mod ui;
mod util;
mod workers;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("WinTune")
            .with_inner_size([1040.0, 700.0])
            .with_min_inner_size([860.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native("WinTune", opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
