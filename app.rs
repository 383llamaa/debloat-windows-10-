use crate::{
    backup::{Manager, Session},
    logging,
    optimization::{self, Preview, PRESETS},
    system::{
        applications::{AppItem, Safety},
        hardware::{self, HwStatic, StartupItem},
        services::Service,
        store::StoreApp,
    },
    ui,
    util,
    workers::{self, optimizer, scanner, Msg},
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Debloat,
    Optimization,
    Presets,
    Apps,
    Settings,
}
impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Dashboard, Tab::Debloat, Tab::Optimization, Tab::Presets, Tab::Apps, Tab::Settings];
    pub fn name(self) -> &'static str {
        match self {
            Tab::Dashboard => "Dashboard",
            Tab::Debloat => "Debloat",
            Tab::Optimization => "Optimization",
            Tab::Presets => "Presets",
            Tab::Apps => "Apps",
            Tab::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OptTab {
    Privacy,
    Performance,
    Gaming,
    Services,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub custom_ids: Vec<String>,
    pub profile: String,
    pub refresh_secs: u64,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { custom_ids: vec![], profile: "None".into(), refresh_secs: 3 }
    }
}

pub struct Toast {
    pub text: String,
    pub ok: bool,
    pub until: Instant,
}

pub enum Confirm {
    Apply { label: String, ids: Vec<&'static str>, apps: Vec<(AppItem, bool)>, lines: Vec<String>, irreversible: bool, preset: Option<String> },
    Undo { id: String, label: String },
    Import,
    Service { name: String, display: String, mode: &'static str },
    RestorePoint,
    Install { apps: Vec<(String, String)> },
}

pub struct App {
    pub ctx: egui::Context,
    pub tab: Tab,
    pub tab_since: Instant,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub dir: PathBuf,
    pub mgr: Manager,
    pub settings: Settings,

    pub sys: sysinfo::System,
    pub hw: HwStatic,
    pub admin: bool,
    pub last_refresh: Instant,
    pub cpu: f32,
    pub mem_total: u64,
    pub mem_avail: u64,

    pub apps: Vec<AppItem>,
    pub apps_scanned: bool,
    pub apps_warn: Option<String>,
    pub services: Vec<Service>,
    pub services_scanned: bool,
    pub startup: Vec<StartupItem>,
    pub status: HashMap<&'static str, Option<bool>>,
    pub sessions: Vec<Session>,

    pub search: String,
    pub opt_tab: OptTab,
    pub only_recommended: bool,
    pub also_prov: bool,
    pub preset_idx: usize,
    pub preview: Option<Preview>,
    pub preview_dirty: bool,
    pub export_path: String,
    pub import_path: String,
    pub log_text: String,
    pub store_query: String,
    pub store_results: Vec<StoreApp>,
    pub store_searched: Option<String>,
    pub store_sel: Vec<(String, String)>,

    pub busy: Option<String>,
    pub progress: f32,
    pub toasts: Vec<Toast>,
    pub confirm: Option<Confirm>,
    pub make_rp: bool,
    chain_services: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::theme::apply(&cc.egui_ctx);
        let dir = util::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        logging::init(&dir);

        let mut sys = sysinfo::System::new();
        sys.refresh_cpu();
        sys.refresh_memory();
        let hw = hardware::detect(&sys);
        logging::info(&format!("Windows detected: {} | CPU: {}", hw.windows, hw.cpu));
        if hw.build >= 22000 {
            logging::warn("Windows 11 build detected; this tool targets Windows 10");
        }
        let admin = hardware::is_admin();
        logging::info(if admin { "Running with administrator rights" } else { "Running without administrator rights" });

        let settings: Settings = std::fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let (tx, rx) = channel();
        let mgr = Manager::new(&dir);
        let mut app = App {
            ctx: cc.egui_ctx.clone(),
            tab: Tab::Dashboard,
            tab_since: Instant::now(),
            tx,
            rx,
            sessions: mgr.list(),
            mgr,
            export_path: dir.join("wintune-backup-export.json").to_string_lossy().to_string(),
            import_path: String::new(),
            dir,
            settings,
            cpu: 0.0,
            mem_total: sys.total_memory(),
            mem_avail: sys.available_memory(),
            sys,
            hw,
            admin,
            last_refresh: Instant::now(),
            apps: vec![],
            apps_scanned: false,
            apps_warn: None,
            services: vec![],
            services_scanned: false,
            startup: hardware::startup_items(),
            status: HashMap::new(),
            search: String::new(),
            opt_tab: OptTab::Privacy,
            only_recommended: false,
            also_prov: false,
            preset_idx: 0,
            preview: None,
            preview_dirty: true,
            log_text: String::new(),
            store_query: String::new(),
            store_results: vec![],
            store_searched: None,
            store_sel: vec![],
            busy: None,
            progress: 0.0,
            toasts: vec![],
            confirm: None,
            make_rp: true,
            chain_services: false,
        };
        app.refresh_status();
        app
    }

    // ---------- helpers ----------
    pub fn toast(&mut self, text: impl Into<String>, ok: bool) {
        self.toasts.push(Toast { text: text.into(), ok, until: Instant::now() + Duration::from_secs(if ok { 5 } else { 9 }) });
    }

    pub fn save_settings(&self) {
        if let Ok(j) = serde_json::to_string_pretty(&self.settings) {
            let _ = std::fs::write(self.dir.join("settings.json"), j);
        }
    }

    pub fn refresh_status(&mut self) {
        self.status = optimization::TWEAKS.iter().map(|t| (t.id, optimization::is_applied(t))).collect();
    }

    pub fn reg_active_counts(&self) -> (usize, usize) {
        let known: Vec<_> = self.status.values().filter_map(|v| *v).collect();
        (known.iter().filter(|b| **b).count(), known.len())
    }

    fn after_change(&mut self) {
        self.sessions = self.mgr.list();
        self.startup = hardware::startup_items();
        self.refresh_status();
        self.preview_dirty = true;
    }

    fn spawn<F>(&mut self, label: &str, job: F)
    where
        F: FnOnce(&dyn Fn(Msg)) + Send + 'static,
    {
        self.busy = Some(label.to_string());
        self.progress = 0.0;
        workers::spawn(self.tx.clone(), self.ctx.clone(), job);
    }

    // ---------- scans ----------
    pub fn scan_apps(&mut self) {
        self.spawn("Scanning installed applications...", |s| scanner::scan_apps(s));
    }
    pub fn scan_services(&mut self) {
        self.spawn("Scanning services...", |s| scanner::scan_services(s));
    }

    // ---------- presets / apply ----------
    pub fn preset_name(&self, idx: usize) -> String {
        PRESETS.get(idx).map(|p| p.name.to_string()).unwrap_or_else(|| "Custom".into())
    }
    pub fn preset_ids(&self, idx: usize) -> (Vec<&'static str>, bool) {
        match PRESETS.get(idx) {
            Some(p) => (p.ids.to_vec(), p.remove_apps),
            None => (self.settings.custom_ids.iter().filter_map(|i| optimization::find(i)).map(|t| t.id).collect(), false),
        }
    }
    pub fn rebuild_preview(&mut self) {
        let (ids, rm) = self.preset_ids(self.preset_idx);
        self.preview = Some(optimization::preview(&ids, rm, &self.apps, self.apps_scanned, &self.services));
        self.preview_dirty = false;
    }
    fn recommended_apps(&self) -> Vec<(AppItem, bool)> {
        self.apps.iter().filter(|a| a.safety == Safety::Recommended && a.full_name.is_some()).map(|a| (a.clone(), false)).collect()
    }

    pub fn request_preset(&mut self, idx: usize) {
        let (ids, rm) = self.preset_ids(idx);
        if ids.is_empty() && !rm {
            self.toast("This preset has no changes selected.", false);
            return;
        }
        let apps = if rm && self.apps_scanned { self.recommended_apps() } else { vec![] };
        let p = optimization::preview(&ids, rm, &self.apps, self.apps_scanned, &self.services);
        let mut lines = vec![format!("{} change(s) will be made.", p.total)];
        lines.extend(p.settings.iter().cloned());
        lines.extend(p.services.iter().cloned());
        lines.extend(p.power.iter().cloned());
        if !p.apps.is_empty() {
            lines.push(format!("Apps to remove: {}", p.apps.join(", ")));
        }
        let name = self.preset_name(idx);
        self.confirm = Some(Confirm::Apply { label: format!("Preset: {name}"), ids, irreversible: !apps.is_empty(), apps, lines, preset: Some(name) });
    }

    pub fn request_tweak(&mut self, id: &'static str) {
        let Some(t) = optimization::find(id) else { return };
        self.confirm = Some(Confirm::Apply {
            label: t.title.to_string(),
            ids: vec![id],
            apps: vec![],
            lines: vec![t.title.to_string(), t.desc.to_string(), format!("Effect: {}", t.effect)],
            irreversible: false,
            preset: None,
        });
    }

    pub fn request_remove_selected(&mut self) {
        let apps: Vec<(AppItem, bool)> =
            self.apps.iter().filter(|a| a.selected && a.safety != Safety::Locked).map(|a| (a.clone(), self.also_prov)).collect();
        if apps.is_empty() {
            self.toast("Select at least one application first.", false);
            return;
        }
        let mut lines = vec![format!("{} application(s) will be uninstalled:", apps.len())];
        lines.extend(apps.iter().map(|(a, _)| format!("- {} ({})", a.name, a.safety.label())));
        if apps.iter().any(|(a, _)| a.safety == Safety::Advanced) {
            lines.push("Some selected items are 'Advanced removal': removing them can break related Windows features.".into());
        }
        self.confirm = Some(Confirm::Apply { label: format!("Remove {} app(s)", apps.len()), ids: vec![], apps, lines, irreversible: true, preset: None });
    }

    pub fn request_undo_latest(&mut self) {
        match self.mgr.latest_undoable() {
            Some(s) => self.confirm = Some(Confirm::Undo { id: s.id.clone(), label: format!("{} ({})", s.label, s.time) }),
            None => self.toast("There is nothing to undo.", false),
        }
    }

    fn run_confirmed(&mut self, c: Confirm) {
        let mgr = self.mgr.clone();
        match c {
            Confirm::Apply { label, ids, apps, preset, .. } => {
                let rp = self.make_rp;
                self.spawn(&format!("{label}..."), move |s| optimizer::apply(&mgr, &label, &ids, &apps, rp, preset, s));
            }
            Confirm::Undo { id, .. } => self.spawn("Restoring previous values...", move |s| optimizer::undo(&mgr, &id, s)),
            Confirm::Import => {
                let p = self.import_path.clone();
                self.spawn("Importing backup...", move |s| optimizer::import(&mgr, &p, s));
            }
            Confirm::Service { name, display, mode } => {
                self.spawn("Changing service...", move |s| optimizer::set_service(&mgr, &name, &display, mode, s));
            }
            Confirm::RestorePoint => self.spawn("Creating restore point...", |s| optimizer::restore_point(s)),
            Confirm::Install { apps } => {
                self.store_sel.clear();
                self.spawn("Installing applications...", move |s| optimizer::install_apps(&apps, s));
            }
        }
    }

    pub fn search_store(&mut self) {
        let q = self.store_query.trim().to_string();
        if let Err(e) = store::valid_query(&q) {
            self.toast(e, false);
            return;
        }
        self.store_searched = Some(q.clone());
        self.spawn(&format!("Searching winget for '{q}'..."), move |s| scanner::search_store(&q, s));
    }

    pub fn request_install(&mut self) {
        if self.store_sel.is_empty() {
            self.toast("Select at least one app first.", false);
            return;
        }
        self.confirm = Some(Confirm::Install { apps: self.store_sel.clone() });
    }

    pub fn export_backup(&mut self) {
        let (mgr, p) = (self.mgr.clone(), self.export_path.clone());
        self.spawn("Exporting backup...", move |s| optimizer::export(&mgr, &p, s));
    }

    pub fn toggle_startup(&mut self, i: usize) {
        let Some(item) = self.startup.get(i).cloned() else { return };
        let (mgr, en) = (self.mgr.clone(), !item.enabled);
        self.spawn("Updating startup entry...", move |s| optimizer::toggle_startup(&mgr, &item, en, s));
    }

    pub fn relaunch_admin(&mut self) {
        self.spawn("Requesting administrator rights...", |s| {
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().replace('\'', "''")).unwrap_or_default();
            match util::ps(&format!("Start-Process -FilePath '{exe}' -Verb RunAs")) {
                Ok(_) => {
                    logging::info("Relaunching with administrator rights");
                    s(Msg::Quit);
                }
                Err(e) => s(Msg::done(false, format!("Elevation was cancelled or failed: {e}"))),
            }
        });
    }

    // ---------- message pump ----------
    fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Apps(r) => match r {
                    Ok((v, w)) => {
                        let n = v.len();
                        self.apps = v;
                        self.apps_scanned = true;
                        self.apps_warn = w;
                        self.preview_dirty = true;
                        self.toast(format!("Scan complete: {n} packages found."), true);
                    }
                    Err(e) => self.toast(format!("Application scan failed: {e}"), false),
                },
                Msg::Services(r) => match r {
                    Ok(v) => {
                        self.services = v;
                        self.services_scanned = true;
                        self.preview_dirty = true;
                    }
                    Err(e) => self.toast(format!("Service scan failed: {e}"), false),
                },
                Msg::Store(r) => match r {
                    Ok(v) => self.store_results = v,
                    Err(e) => {
                        self.store_results.clear();
                        self.toast(format!("App search failed: {e}"), false);
                    }
                },
                Msg::Progress(p, t) => {
                    self.progress = p;
                    self.busy = Some(t);
                    continue;
                }
                Msg::Done { ok, text, profile, apps, services } => {
                    self.toast(text, ok);
                    if let Some(p) = profile {
                        self.settings.profile = p;
                        self.save_settings();
                    }
                    self.after_change();
                    self.busy = None;
                    if apps && self.apps_scanned {
                        self.chain_services = services && self.services_scanned;
                        self.scan_apps();
                        continue;
                    } else if services && self.services_scanned {
                        self.scan_services();
                        continue;
                    }
                    continue;
                }
                Msg::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    continue;
                }
            }
            // scan messages end the busy state unless a chained scan follows
            self.busy = None;
            if self.chain_services {
                self.chain_services = false;
                self.scan_services();
            }
        }
    }

    fn refresh_metrics(&mut self, ctx: &egui::Context) {
        if self.tab != Tab::Dashboard {
            return;
        }
        let iv = Duration::from_secs(self.settings.refresh_secs.clamp(2, 30));
        if self.last_refresh.elapsed() >= iv {
            self.sys.refresh_cpu();
            self.sys.refresh_memory();
            self.cpu = self.sys.global_cpu_info().cpu_usage();
            self.mem_total = self.sys.total_memory();
            self.mem_avail = self.sys.available_memory();
            self.last_refresh = Instant::now();
        }
        ctx.request_repaint_after(iv.saturating_sub(self.last_refresh.elapsed()) + Duration::from_millis(50));
    }

    fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(c) = self.confirm.take() else { return };
        let (title, lines, irrev, offer_rp): (String, Vec<String>, bool, bool) = match &c {
            Confirm::Apply { label, lines, irreversible, apps, ids, .. } => {
                (format!("Confirm: {label}"), lines.clone(), *irreversible, !apps.is_empty() || ids.len() > 3)
            }
            Confirm::Undo { label, .. } => ("Restore previous values".into(), vec![format!("Restore the values recorded before: {label}"), "Application removals cannot be undone.".into()], false, false),
            Confirm::Import => ("Import backup".into(), vec![format!("Import backup operations from: {}", self.import_path)], false, false),
            Confirm::Service { name, display, mode } => (
                "Change service startup".into(),
                vec![format!("{display} ({name})"), format!("New startup type: {}", crate::system::services::mode_label(mode)), "Takes effect fully after a restart.".into()],
                false,
                false,
            ),
            Confirm::Install { apps } => {
                let mut l = vec![format!("{} application(s) will be downloaded and installed with winget:", apps.len())];
                l.extend(apps.iter().map(|(id, n)| format!("- {n} ({id})")));
                l.push("Installers may open their own windows or a UAC prompt. Installed apps are not tracked by the undo system; remove them from Windows Settings.".into());
                ("Install applications".into(), l, false, false)
            }
            Confirm::RestorePoint => ("Create restore point".into(), vec!["Create a Windows System Restore point now?".into(), "Windows may limit this to one per 24 hours.".into()], false, false),
        };
        let mut decision = 0;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(560.0);
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for l in &lines {
                        ui.label(l);
                    }
                });
                if irrev {
                    ui.add_space(6.0);
                    ui.colored_label(ui::theme::BAD, "App removal cannot be undone by this tool. Reinstall from the Microsoft Store if needed.");
                }
                if offer_rp {
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.make_rp, "Create a System Restore point first (recommended)");
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Confirm").clicked() {
                        decision = 1;
                    }
                    if ui.button("Cancel").clicked() {
                        decision = 2;
                    }
                });
            });
        match decision {
            1 => {
                if !offer_rp {
                    self.make_rp = false;
                }
                let rp = self.make_rp;
                self.run_confirmed(c);
                self.make_rp = rp;
            }
            2 => {}
            _ => self.confirm = Some(c),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && self.busy.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.toast("An operation is still running. Please wait for it to finish before closing.", false);
        }
        self.refresh_metrics(ctx);

        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for t in Tab::ALL {
                    let sel = self.tab == t;
                    if ui.add(egui::SelectableLabel::new(sel, egui::RichText::new(t.name()).size(16.0))).clicked() && !sel {
                        self.tab = t;
                        self.tab_since = Instant::now();
                        if t == Tab::Settings {
                            self.log_text = logging::tail(200);
                        }
                    }
                    ui.add_space(8.0);
                }
            });
            ui.add_space(4.0);
        });

        if let Some(b) = self.busy.clone() {
            egui::TopBottomPanel::bottom("busy").show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(b);
                    ui.add(egui::ProgressBar::new(self.progress).animate(self.progress <= 0.0).desired_width(220.0));
                });
                ui.add_space(4.0);
            });
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            let t = (self.tab_since.elapsed().as_secs_f32() / 0.18).min(1.0);
            if t < 1.0 {
                ctx.request_repaint();
            }
            ui.set_opacity(0.25 + 0.75 * t);
            ui::show(self, ui);
        });

        self.confirm_window(ctx);

        self.toasts.retain(|t| t.until > Instant::now());
        if !self.toasts.is_empty() {
            egui::Area::new(egui::Id::new("toasts")).anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-14.0, -14.0)).show(ctx, |ui| {
                for t in &self.toasts {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.colored_label(if t.ok { ui::theme::OK } else { ui::theme::BAD }, &t.text);
                    });
                }
            });
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}
