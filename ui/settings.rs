use super::theme;
use crate::{app::{App, Confirm}, logging};
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Settings");
    let idle = app.busy.is_none();
    let mut undo: Option<String> = None;
    let mut export = false;
    let mut import = false;
    let mut elevate = false;
    let mut rp = false;
    let mut reload_log = false;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.label(egui::RichText::new("General").strong());
        if app.admin {
            ui.colored_label(theme::OK, "Running as administrator.");
        } else {
            ui.colored_label(theme::WARN, "Not running as administrator. User-level settings work; system-wide changes need elevation.");
            if ui.add_enabled(idle, egui::Button::new("Restart as administrator")).clicked() {
                elevate = true;
            }
        }
        ui.horizontal(|ui| {
            ui.label("Dashboard refresh interval (seconds)");
            let mut s = app.settings.refresh_secs;
            if ui.add(egui::Slider::new(&mut s, 2..=30)).changed() {
                app.settings.refresh_secs = s;
                app.save_settings();
            }
        });
        ui.label(format!("Data folder: {}", app.dir.display()));
        if ui.add_enabled(idle, egui::Button::new("Create system restore point")).clicked() {
            rp = true;
        }

        ui.add_space(10.0);
        ui.label(egui::RichText::new("Backup and change history").strong());
        ui.horizontal(|ui| {
            if ui.add_enabled(idle, egui::Button::new("Undo last operation")).clicked() {
                undo = app.mgr.latest_undoable().map(|s| s.id);
                if undo.is_none() {
                    app.toast("There is nothing to undo.", false);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.export_path).desired_width(380.0));
            if ui.add_enabled(idle, egui::Button::new("Export backup")).clicked() {
                export = true;
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.import_path).hint_text("Path of a backup .json to import").desired_width(380.0));
            if ui.add_enabled(idle && !app.import_path.trim().is_empty(), egui::Button::new("Import backup")).clicked() {
                import = true;
            }
        });
        if app.sessions.is_empty() {
            ui.label("No changes have been recorded yet.");
        }
        for s in &app.sessions {
            egui::CollapsingHeader::new(format!("{}  -  {}{}", s.time, s.label, if s.undone { "  [restored]" } else { "" })).id_salt(&s.id).show(ui, |ui| {
                for e in &s.entries {
                    let t = egui::RichText::new(e.describe()).small();
                    ui.label(if e.reversible() { t } else { t.color(theme::WARN) });
                }
                if !s.undone && s.has_reversible() && ui.add_enabled(idle, egui::Button::new("Restore previous configuration")).clicked() {
                    undo = Some(s.id.clone());
                }
            });
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Log (LOGS.TXT, last 200 lines)").strong());
            if ui.button("Refresh").clicked() {
                reload_log = true;
            }
        });
        if let Some(p) = logging::path() {
            ui.label(egui::RichText::new(p.display().to_string()).small().weak());
        }
        egui::ScrollArea::vertical().id_salt("log").max_height(220.0).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut app.log_text.as_str()).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
        });
    });

    if reload_log {
        app.log_text = logging::tail(200);
    }
    if elevate {
        app.relaunch_admin();
    }
    if rp {
        app.confirm = Some(Confirm::RestorePoint);
    }
    if export {
        app.export_backup();
    }
    if import {
        app.confirm = Some(Confirm::Import);
    }
    if let Some(id) = undo {
        if let Some(s) = app.sessions.iter().find(|s| s.id == id) {
            app.confirm = Some(Confirm::Undo { id: id.clone(), label: format!("{} ({})", s.label, s.time) });
        }
    }
}
