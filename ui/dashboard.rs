use super::theme;
use crate::{app::App, util};
use eframe::egui;

enum Act {
    Preset(usize),
    Scan,
    RestorePoint,
    Undo,
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Dashboard");
    ui.add_space(4.0);
    let installed = if app.apps_scanned {
        app.apps.iter().filter(|a| a.full_name.is_some()).count().to_string()
    } else {
        "not scanned yet".into()
    };
    let (active, known) = app.reg_active_counts();
    let startup_on = app.startup.iter().filter(|s| s.enabled).count();

    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::Grid::new("sys").num_columns(2).spacing([28.0, 6.0]).show(ui, |ui| {
            let mut row = |k: &str, v: String| {
                ui.label(egui::RichText::new(k).weak());
                ui.label(v);
                ui.end_row();
            };
            row("Windows", app.hw.windows.clone());
            row("CPU", format!("{} ({} logical cores)", app.hw.cpu, app.hw.cores));
            row("Installed RAM (usable)", util::gib(app.mem_total));
            row("Memory available", format!("{} of {}", util::gib(app.mem_avail), util::gib(app.mem_total)));
            row("Installed applications", installed);
            row("Startup applications", format!("{} enabled of {}", startup_on, app.startup.len()));
            row("Current profile", app.settings.profile.clone());
            row("Optimization status", format!("{active} of {known} registry optimizations active"));
            row("Administrator", if app.admin { "Yes".into() } else { "No (needed for system-wide changes)".into() });
        });
    });

    ui.add_space(6.0);
    let used = app.mem_total.saturating_sub(app.mem_avail);
    ui.add(egui::ProgressBar::new((app.cpu / 100.0).clamp(0.0, 1.0)).text(format!("CPU {:.0}%", app.cpu)));
    ui.add(egui::ProgressBar::new(if app.mem_total > 0 { used as f32 / app.mem_total as f32 } else { 0.0 }).text(format!("RAM {} used", util::gib(used))));
    if app.hw.build >= 22000 {
        ui.colored_label(theme::WARN, "Windows 11 detected. This tool targets Windows 10; some settings may behave differently.");
    }

    ui.add_space(10.0);
    ui.label(egui::RichText::new("Quick actions").strong());
    let idle = app.busy.is_none();
    let mut act = None;
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(idle, egui::Button::new("Apply Everyday preset")).clicked() {
            act = Some(Act::Preset(0));
        }
        if ui.add_enabled(idle, egui::Button::new("Apply Gaming preset")).clicked() {
            act = Some(Act::Preset(1));
        }
        if ui.add_enabled(idle, egui::Button::new("Scan for unnecessary applications")).clicked() {
            act = Some(Act::Scan);
        }
        if ui.add_enabled(idle, egui::Button::new("Create restore point")).clicked() {
            act = Some(Act::RestorePoint);
        }
        if ui.add_enabled(idle, egui::Button::new("Undo recent changes")).clicked() {
            act = Some(Act::Undo);
        }
    });
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Optimization status counts only registry-based settings. No performance gain is promised; results depend on your system.").small().weak());

    match act {
        Some(Act::Preset(i)) => app.request_preset(i),
        Some(Act::Scan) => {
            app.scan_apps();
            app.tab = crate::app::Tab::Debloat;
            app.tab_since = std::time::Instant::now();
        }
        Some(Act::RestorePoint) => app.confirm = Some(crate::app::Confirm::RestorePoint),
        Some(Act::Undo) => app.request_undo_latest(),
        None => {}
    }
}
