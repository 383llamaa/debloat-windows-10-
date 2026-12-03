pub mod apps;
pub mod dashboard;
pub mod debloat;
pub mod optimization;
pub mod presets;
pub mod settings;
pub mod theme;

use crate::app::{App, Tab};
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    match app.tab {
        Tab::Dashboard => dashboard::show(app, ui),
        Tab::Debloat => debloat::show(app, ui),
        Tab::Optimization => optimization::show(app, ui),
        Tab::Presets => presets::show(app, ui),
        Tab::Apps => apps::show(app, ui),
        Tab::Settings => settings::show(app, ui),
    }
}
