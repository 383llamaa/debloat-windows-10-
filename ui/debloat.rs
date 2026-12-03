use super::theme;
use crate::{
    app::App,
    system::applications::{Category, Safety},
};
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Debloat");
    let idle = app.busy.is_none();
    let mut scan = false;
    let mut remove = false;
    let mut pick_rec = false;
    let mut clear = false;

    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.search).hint_text("Search name, publisher, package...").desired_width(260.0));
        if ui.add_enabled(idle, egui::Button::new("Scan applications")).clicked() {
            scan = true;
        }
        ui.add_enabled_ui(app.apps_scanned, |ui| {
            if ui.button("Select recommended").clicked() {
                pick_rec = true;
            }
            if ui.button("Clear selection").clicked() {
                clear = true;
            }
        });
        let n = app.apps.iter().filter(|a| a.selected).count();
        if ui.add_enabled(idle && n > 0, egui::Button::new(format!("Uninstall selected ({n})"))).clicked() {
            remove = true;
        }
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut app.only_recommended, "Only recommended removals");
        ui.checkbox(&mut app.also_prov, "Also remove provisioned copy (affects new user accounts; needs administrator)");
    });
    if let Some(w) = &app.apps_warn {
        ui.colored_label(theme::WARN, w);
    }
    ui.add_space(4.0);

    if !app.apps_scanned {
        ui.label("Press 'Scan applications' to list installed Microsoft Store and provisioned packages. Nothing is removed without confirmation.");
        apply(app, scan, remove, pick_rec, clear);
        return;
    }

    let q = app.search.to_ascii_lowercase();
    let only_rec = app.only_recommended;
    let visible: Vec<usize> = app
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| (q.is_empty() || a.hay.contains(&q)) && (!only_rec || a.safety == Safety::Recommended))
        .map(|(i, _)| i)
        .collect();

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for cat in Category::ALL {
            let items: Vec<usize> = visible.iter().copied().filter(|&i| app.apps[i].category == cat).collect();
            if items.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(format!("{} ({})", cat.name(), items.len())).default_open(true).show(ui, |ui| {
                for i in items {
                    let a = &mut app.apps[i];
                    ui.horizontal(|ui| {
                        let locked = a.safety == Safety::Locked;
                        ui.add_enabled(!locked && idle, egui::Checkbox::new(&mut a.selected, ""));
                        let color = match a.safety {
                            Safety::Recommended => theme::OK,
                            Safety::Optional => theme::ACCENT,
                            Safety::Advanced => theme::WARN,
                            Safety::Locked => egui::Color32::GRAY,
                        };
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&a.name).strong());
                                ui.colored_label(color, a.safety.label());
                            });
                            let id = a.full_name.as_deref().or(a.prov_name.as_deref()).unwrap_or("");
                            let tag = if a.full_name.is_none() { " | provisioned only" } else if a.prov_name.is_some() { " | also provisioned" } else { "" };
                            ui.label(egui::RichText::new(format!("{} | {}{}", if a.publisher.is_empty() { "unknown publisher" } else { &a.publisher }, id, tag)).small().weak());
                        });
                    });
                }
            });
        }
    });
    apply(app, scan, remove, pick_rec, clear);
}

fn apply(app: &mut App, scan: bool, remove: bool, pick_rec: bool, clear: bool) {
    if scan {
        app.scan_apps();
    }
    if pick_rec {
        for a in app.apps.iter_mut() {
            a.selected = a.safety == Safety::Recommended;
        }
    }
    if clear {
        for a in app.apps.iter_mut() {
            a.selected = false;
        }
    }
    if remove {
        app.request_remove_selected();
    }
}
