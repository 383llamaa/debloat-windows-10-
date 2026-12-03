use super::theme;
use crate::{app::App, optimization::{PRESETS, TWEAKS}};
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Presets");
    let custom_idx = PRESETS.len();
    ui.horizontal(|ui| {
        for i in 0..=custom_idx {
            let name = app.preset_name(i);
            if ui.selectable_label(app.preset_idx == i, name).clicked() {
                app.preset_idx = i;
                app.preview_dirty = true;
            }
        }
    });
    ui.separator();
    if app.preview_dirty || app.preview.is_none() {
        app.rebuild_preview();
    }
    let idle = app.busy.is_none();
    let mut apply = false;
    let mut save = false;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if let Some(p) = PRESETS.get(app.preset_idx) {
            ui.label(p.desc);
        } else {
            ui.label("Pick individual optimizations and save them as your own preset.");
            let mut changed = false;
            for t in TWEAKS {
                let mut on = app.settings.custom_ids.iter().any(|i| i == t.id);
                if ui.checkbox(&mut on, t.title).changed() {
                    app.settings.custom_ids.retain(|i| i != t.id);
                    if on {
                        app.settings.custom_ids.push(t.id.to_string());
                    }
                    changed = true;
                }
            }
            if changed {
                app.preview_dirty = true;
            }
            if ui.button("Save custom preset").clicked() {
                save = true;
            }
        }
        ui.add_space(8.0);
        if let Some(p) = &app.preview {
            ui.label(egui::RichText::new(format!("Preview: {} change(s)", p.total)).strong());
            section(ui, "Settings that will be modified", &p.settings);
            section(ui, "Services that will be changed", &p.services);
            section(ui, "Power plan", &p.power);
            section(ui, "Applications that will be removed", &p.apps);
            section(ui, "Potential consequences", &p.consequences);
            for n in &p.notes {
                ui.colored_label(theme::WARN, n);
            }
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("No FPS or memory savings are promised; measure on your own system.").small().weak());
        if ui.add_enabled(idle, egui::Button::new("Review and apply preset...")).clicked() {
            apply = true;
        }
    });

    if save {
        app.save_settings();
        app.toast("Custom preset saved.", true);
    }
    if apply {
        app.request_preset(app.preset_idx);
    }
}

fn section(ui: &mut egui::Ui, title: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(format!("{title} ({})", items.len())).default_open(true).show(ui, |ui| {
        for i in items {
            ui.label(egui::RichText::new(i).small());
        }
    });
}
