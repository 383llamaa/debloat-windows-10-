use super::Msg;
use crate::{
    backup::{Entry, Manager, Session},
    logging,
    optimization::{self, Action, Tweak},
    system::{
        applications::{self, AppItem},
        hardware::{self, StartupItem},
        power, registry, restore, services,
    },
};

/// Applies one catalog entry. Ok(None) = nothing to do (already set / not present).
fn apply_tweak(t: &Tweak) -> Result<Option<Entry>, String> {
    match &t.action {
        Action::Dword { hive, path, name, value } => {
            let old = registry::read(*hive, path, name)?;
            let new = registry::Val::Dword(*value);
            if old == new {
                logging::info(&format!("Registry already set, skipped: {}\\{}", hive.short(), name));
                return Ok(None);
            }
            registry::write(*hive, path, name, &new)?;
            logging::info(&format!("Registry change: {}\\{}\\{} {} -> {}", hive.short(), path, name, old.show(), new.show()));
            Ok(Some(Entry::Reg { hive: *hive, path: path.to_string(), name: name.to_string(), old, new }))
        }
        Action::Service { name, mode } => {
            let old = match services::get_start(name) {
                Ok(o) => o,
                Err(e) if e.contains("1060") => {
                    logging::warn(&format!("Service {name} not present, skipped"));
                    return Ok(None);
                }
                Err(e) => return Err(e),
            };
            if old == *mode {
                return Ok(None);
            }
            services::set_start(name, "", mode)?;
            logging::info(&format!("Service change: {name} {old} -> {mode}"));
            Ok(Some(Entry::Service { name: name.to_string(), old_start: old.to_string(), new_start: mode.to_string() }))
        }
        Action::Power { guid } => {
            let old = power::active()?;
            if old.eq_ignore_ascii_case(guid) {
                return Ok(None);
            }
            power::set(guid)?;
            logging::info(&format!("Power plan change: {old} -> {guid}"));
            Ok(Some(Entry::Power { old_guid: old, new_guid: guid.to_string() }))
        }
    }
}

pub fn apply(
    mgr: &Manager,
    label: &str,
    ids: &[&'static str],
    apps: &[(AppItem, bool)],
    restore_point: bool,
    profile: Option<String>,
    send: &dyn Fn(Msg),
) {
    logging::info(&format!("Applying: {label} ({} settings, {} apps)", ids.len(), apps.len()));
    let total = (ids.len() + apps.len() + restore_point as usize).max(1) as f32;
    let mut done = 0f32;
    if restore_point {
        send(Msg::Progress(0.0, "Creating system restore point...".into()));
        if let Err(e) = restore::create() {
            logging::error(&format!("Restore point failed: {e}"));
            send(Msg::done(false, format!("Restore point failed, nothing was changed: {e}")));
            return;
        }
        logging::info("System restore point created");
        done += 1.0;
    }

    let mut sess = Session::new(label);
    let (mut ok, mut skipped, mut failed) = (0, 0, 0);
    let mut first_err: Option<String> = None;
    let mut note_err = |e: String| {
        if first_err.is_none() {
            first_err = Some(e);
        }
    };

    for id in ids {
        send(Msg::Progress(done / total, format!("Applying: {id}")));
        done += 1.0;
        let Some(t) = optimization::find(id) else { continue };
        match apply_tweak(t) {
            Ok(Some(e)) => {
                sess.entries.push(e);
                let _ = mgr.save(&sess);
                ok += 1;
            }
            Ok(None) => skipped += 1,
            Err(e) => {
                failed += 1;
                logging::error(&format!("{} failed: {e}", t.title));
                note_err(format!("{}: {e}", t.title));
            }
        }
    }

    let mut removed_any = false;
    for (app, prov) in apps {
        send(Msg::Progress(done / total, format!("Removing {}", app.name)));
        done += 1.0;
        match applications::remove(app, *prov) {
            Ok(()) => {
                logging::info(&format!("Application removed: {}", app.name));
                sess.entries.push(Entry::AppRemoved {
                    name: app.name.clone(),
                    package: app.full_name.clone().or(app.prov_name.clone()).unwrap_or_default(),
                });
                let _ = mgr.save(&sess);
                removed_any = true;
                ok += 1;
            }
            Err(e) => {
                failed += 1;
                logging::error(&format!("Removing {} failed: {e}", app.name));
                note_err(format!("{}: {e}", app.name));
            }
        }
    }

    if !sess.entries.is_empty() {
        if let Err(e) = mgr.save(&sess) {
            logging::error(&format!("Could not save backup journal: {e}"));
        }
    }
    let mut text = format!("{label}: {ok} applied, {skipped} already set/not present, {failed} failed.");
    if let Some(e) = first_err {
        text.push_str(&format!(" First error: {e}"));
        if !util_is_admin() {
            text.push_str(" (Run as administrator for system-wide changes.)");
        }
    }
    logging::info(&text);
    let touched_svc = sess.entries.iter().any(|e| matches!(e, Entry::Service { .. }));
    send(Msg::Done { ok: failed == 0, text, profile: if failed == 0 { profile } else { None }, apps: removed_any, services: touched_svc });
}

fn util_is_admin() -> bool {
    hardware::is_admin()
}

pub fn undo(mgr: &Manager, id: &str, send: &dyn Fn(Msg)) {
    send(Msg::Progress(0.2, "Restoring previous values...".into()));
    logging::info(&format!("Restore requested for operation {id}"));
    match mgr.restore(id) {
        Ok((n, problems)) => {
            for p in &problems {
                logging::warn(&format!("Restore: {p}"));
            }
            logging::info(&format!("Restore finished: {n} entries reverted, {} problems", problems.len()));
            let mut text = format!("Restored {n} change(s).");
            if !problems.is_empty() {
                text.push_str(&format!(" {} item(s) could not be restored: {}", problems.len(), problems[0]));
            }
            send(Msg::Done { ok: problems.is_empty(), text, profile: Some("None".into()), apps: false, services: true });
        }
        Err(e) => {
            logging::error(&format!("Restore failed: {e}"));
            send(Msg::done(false, format!("Restore failed: {e}")));
        }
    }
}

pub fn restore_point(send: &dyn Fn(Msg)) {
    send(Msg::Progress(0.3, "Creating system restore point...".into()));
    match restore::create() {
        Ok(()) => {
            logging::info("System restore point created");
            send(Msg::done(true, "System restore point created."));
        }
        Err(e) => {
            logging::error(&format!("Restore point failed: {e}"));
            send(Msg::done(false, format!("Restore point failed: {e}")));
        }
    }
}

pub fn set_service(mgr: &Manager, name: &str, display: &str, mode: &str, send: &dyn Fn(Msg)) {
    send(Msg::Progress(0.3, format!("Changing {name}...")));
    let res = (|| -> Result<Entry, String> {
        let old = services::get_start(name)?;
        services::set_start(name, display, mode)?;
        Ok(Entry::Service { name: name.into(), old_start: old.into(), new_start: mode.into() })
    })();
    match res {
        Ok(e) => {
            logging::info(&format!("Service change: {}", e.describe()));
            let mut s = Session::new(&format!("Service {name} -> {mode}"));
            s.entries.push(e);
            let _ = mgr.save(&s);
            send(Msg::Done { ok: true, text: format!("{name} startup type set to {}.", services::mode_label(mode)), profile: None, apps: false, services: true });
        }
        Err(e) => {
            logging::error(&format!("Service change failed for {name}: {e}"));
            send(Msg::done(false, format!("Could not change {name}: {e}")));
        }
    }
}

pub fn toggle_startup(mgr: &Manager, item: &StartupItem, enable: bool, send: &dyn Fn(Msg)) {
    match hardware::set_startup(item, enable) {
        Ok((old, new)) => {
            logging::info(&format!("Startup entry {} {}", item.name, if enable { "enabled" } else { "disabled" }));
            let mut s = Session::new(&format!("Startup: {} {}", item.name, if enable { "enabled" } else { "disabled" }));
            s.entries.push(Entry::Reg { hive: item.hive, path: hardware::APPROVED.into(), name: item.name.clone(), old, new });
            let _ = mgr.save(&s);
            send(Msg::done(true, format!("{} will {} at sign-in.", item.name, if enable { "start" } else { "no longer start" })));
        }
        Err(e) => {
            logging::error(&format!("Startup change failed for {}: {e}", item.name));
            send(Msg::done(false, format!("Could not change {}: {e}", item.name)));
        }
    }
}

pub fn export(mgr: &Manager, dest: &str, send: &dyn Fn(Msg)) {
    match mgr.export(dest) {
        Ok(n) => {
            logging::info(&format!("Backup exported ({n} operations)"));
            send(Msg::done(true, format!("Exported {n} operation(s) to {dest}")));
        }
        Err(e) => send(Msg::done(false, format!("Export failed: {e}"))),
    }
}

pub fn import(mgr: &Manager, src: &str, send: &dyn Fn(Msg)) {
    match mgr.import(src) {
        Ok(n) => {
            logging::info(&format!("Backup imported ({n} new operations)"));
            send(Msg::done(true, format!("Imported {n} new operation(s).")));
        }
        Err(e) => send(Msg::done(false, format!("Import failed: {e}"))),
    }
}

pub fn install_apps(apps: &[(String, String)], send: &dyn Fn(Msg)) {
    let total = apps.len().max(1) as f32;
    let (mut ok, mut failed) = (0, 0);
    let mut first: Option<String> = None;
    for (i, (id, name)) in apps.iter().enumerate() {
        send(Msg::Progress(i as f32 / total, format!("Installing {name} ({}/{})...", i + 1, apps.len())));
        match crate::system::store::install(id) {
            Ok(()) => {
                logging::info(&format!("Installed {name} ({id}) via winget"));
                ok += 1;
            }
            Err(e) => {
                failed += 1;
                let last = e.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("unknown error").to_string();
                logging::error(&format!("Install of {id} failed: {last}"));
                first.get_or_insert(format!("{name}: {last}"));
            }
        }
    }
    let mut text = format!("Installs finished: {ok} succeeded, {failed} failed.");
    if let Some(f) = first {
        text.push_str(&format!(" First error: {f}"));
    }
    send(Msg::done(failed == 0, text));
}
