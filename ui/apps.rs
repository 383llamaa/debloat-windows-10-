use crate::{app::App, system::store::CURATED};
use eframe::egui;

fn row(ui: &mut egui::Ui, sel: &mut Vec<(String, String)>, name: &str, id: &str, extra: &str, enabled: bool) {
    ui.horizontal(|ui| {
        let mut on = sel.iter().any(|(i, _)| i == id);
        if ui.add_enabled(enabled, egui::Checkbox::new(&mut on, "")).changed() {
            sel.retain(|(i, _)| i != id);
            if on {
                sel.push((id.to_string(), name.to_string()));
            }
        }
        ui.label(egui::RichText::new(name).strong());
        ui.label(egui::RichText::new(format!("{id} {extra}")).small().weak());
    });
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Apps");
    ui.label(egui::RichText::new("Installs use winget (Windows Package Manager). Installers may show their own prompts.").small().weak());
    let idle = app.busy.is_none();
    let mut search = false;
    let mut install = false;
    ui.horizontal_wrapped(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut app.store_query).hint_text("Type an app name, e.g. VLC").desired_width(260.0));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.add_enabled(idle, egui::Button::new("Search")).clicked() || enter) && idle {
            search = true;
        }
        let n = app.store_sel.len();
        if ui.add_enabled(idle && n > 0, egui::Button::new(format!("Install selected ({n})"))).clicked() {
            install = true;
        }
        if ui.add_enabled(n > 0, egui::Button::new("Clear selection")).clicked() {
            app.store_sel.clear();
        }
    });
    ui.separator();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if let Some(q) = &app.store_searched {
            egui::CollapsingHeader::new(format!("Search results for '{q}' ({})", app.store_results.len())).default_open(true).show(ui, |ui| {
                if app.store_results.is_empty() {
                    ui.label("No matching packages found.");
                }
                for r in &app.store_results {
                    row(ui, &mut app.store_sel, &r.name, &r.id, &format!("| {}", r.version), idle);
                }
            });
        }
        let mut cats: Vec<&str> = CURATED.iter().map(|c| c.0).collect();
        cats.dedup();
        for cat in cats {
            egui::CollapsingHeader::new(cat).default_open(app.store_searched.is_none()).show(ui, |ui| {
                for (_, name, id) in CURATED.iter().filter(|c| c.0 == cat) {
                    row(ui, &mut app.store_sel, name, id, "", idle);
                }
            });
        }
    });
    if search {
        app.search_store();
    }
    if install {
        app.request_install();
    }
}
