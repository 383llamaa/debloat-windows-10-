use super::theme;
use crate::{
    app::{App, OptTab},
    optimization::{Cat, TWEAKS},
    system::services::{mode_label, MODES},
    app::Confirm,
};
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Optimization");
    ui.horizontal(|ui| {
        for (t, n) in [(OptTab::Privacy, "Privacy"), (OptTab::Performance, "Performance"), (OptTab::Gaming, "Gaming"), (OptTab::Services, "Windows Services")] {
            if ui.selectable_label(app.opt_tab == t, n).clicked() {
                app.opt_tab = t;
            }
        }
        ui.add(egui::TextEdit::singleline(&mut app.search).hint_text("Search settings / services...").desired_width(240.0));
    });
    ui.separator();
    let cat = match app.opt_tab {
        OptTab::Privacy => Cat::Privacy,
        OptTab::Performance => Cat::Performance,
        OptTab::Gaming => Cat::Gaming,
        OptTab::Services => Cat::Services,
    };
    let q = app.search.to_ascii_lowercase();
    let idle = app.busy.is_none();
    let mut apply_id: Option<&'static str> = None;
    let mut toggle: Option<usize> = None;
    let mut confirm_svc: Option<(String, String, &'static str)> = None;
    let mut rescan = false;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if app.opt_tab == OptTab::Services {
            ui.label("Recommended changes (curated)");
        }
        for t in TWEAKS.iter().filter(|t| t.cat == cat && (q.is_empty() || t.title.to_ascii_lowercase().contains(&q) || t.desc.to_ascii_lowercase().contains(&q))) {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(t.title).strong());
                        ui.label(t.desc);
                        ui.label(egui::RichText::new(format!("Effect: {}", t.effect)).small().weak());
                        if t.admin && !app.admin {
                            ui.colored_label(theme::WARN, "Requires administrator rights");
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let state = app.status.get(t.id).copied().flatten();
                        let applied = state == Some(true);
                        if ui.add_enabled(idle && !applied, egui::Button::new(if applied { "Applied" } else { "Apply" })).clicked() {
                            apply_id = Some(t.id);
                        }
                    });
                });
            });
        }

        if app.opt_tab == OptTab::Performance {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Startup applications").strong());
            ui.label(egui::RichText::new("Disabling an entry stops it launching at sign-in (same mechanism as Task Manager). Fully reversible.").small().weak());
            for (i, s) in app.startup.iter().enumerate() {
                if !q.is_empty() && !s.name.to_ascii_lowercase().contains(&q) {
                    continue;
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(idle, egui::Button::new(if s.enabled { "Disable" } else { "Enable" })).clicked() {
                        toggle = Some(i);
                    }
                    ui.label(egui::RichText::new(&s.name).strong());
                    ui.label(egui::RichText::new(format!("{} | {}", s.hive.short(), s.command)).small().weak());
                });
            }
            if app.startup.is_empty() {
                ui.label("No startup entries found in the Run keys.");
            }
        }

        if app.opt_tab == OptTab::Services {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("All services").strong());
                if ui.add_enabled(idle, egui::Button::new(if app.services_scanned { "Rescan" } else { "Scan services" })).clicked() {
                    rescan = true;
                }
            });
            ui.label(egui::RichText::new("Locked services (Windows Update, Defender, networking, audio, drivers) cannot be changed here.").small().weak());
            if app.services_scanned {
                for s in app.services.iter().filter(|s| q.is_empty() || s.name.to_ascii_lowercase().contains(&q) || s.display.to_ascii_lowercase().contains(&q)) {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(format!("{}  ({})", s.display, s.name)).strong());
                        if !s.desc.is_empty() {
                            let d: String = s.desc.chars().take(200).collect();
                            ui.label(egui::RichText::new(d).small().weak());
                        }
                        ui.label(format!("Status: {} | Startup: {}", s.state, s.start));
                        if let Some(h) = s.hint {
                            ui.label(egui::RichText::new(h).small().color(theme::WARN));
                        }
                        match s.locked {
                            Some(r) => {
                                ui.colored_label(theme::BAD, format!("Locked: {r}"));
                            }
                            None => {
                                ui.horizontal(|ui| {
                                    for m in MODES {
                                        let cur = match (m, s.start.as_str()) {
                                            ("auto", "Auto") | ("demand", "Manual") | ("disabled", "Disabled") => true,
                                            _ => false,
                                        };
                                        if ui.add_enabled(idle && !cur, egui::Button::new(mode_label(m))).clicked() {
                                            confirm_svc = Some((s.name.clone(), s.display.clone(), m));
                                        }
                                    }
                                });
                            }
                        }
                    });
                }
            } else {
                ui.label("Press 'Scan services' to list services.");
            }
        }
    });

    if let Some(id) = apply_id {
        app.request_tweak(id);
    }
    if let Some(i) = toggle {
        app.toggle_startup(i);
    }
    if let Some((name, display, mode)) = confirm_svc {
        app.confirm = Some(Confirm::Service { name, display, mode });
    }
    if rescan {
        app.scan_services();
    }
}
