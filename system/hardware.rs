use super::registry::{self, Hive, Val};
use winreg::{enums::*, RegKey};

pub struct HwStatic {
    pub windows: String,
    pub build: u32,
    pub cpu: String,
    pub cores: usize,
}

pub fn detect(sys: &sysinfo::System) -> HwStatic {
    let (windows, build) = match RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
    {
        Ok(k) => {
            let g = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            let build_s = g("CurrentBuild");
            let ver = {
                let v = g("DisplayVersion");
                if v.is_empty() { g("ReleaseId") } else { v }
            };
            let ubr: u32 = k.get_value("UBR").unwrap_or(0);
            let build: u32 = build_s.parse().unwrap_or(0);
            (format!("{} {} (build {}.{})", g("ProductName"), ver, build_s, ubr), build)
        }
        Err(_) => ("Unknown Windows version".into(), 0),
    };
    HwStatic {
        windows,
        build,
        cpu: sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_else(|| "Unknown CPU".into()),
        cores: sys.cpus().len(),
    }
}

/// Approximation: administrator rights are present if HKLM\SOFTWARE\Policies can be opened for writing.
pub fn is_admin() -> bool {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Policies", KEY_WRITE)
        .is_ok()
}

#[derive(Clone)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub hive: Hive,
    pub enabled: bool,
}

pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

pub fn startup_items() -> Vec<StartupItem> {
    let mut out = Vec::new();
    for hive in [Hive::Hkcu, Hive::Hklm] {
        let Ok(key) = registry::root(hive).open_subkey(RUN) else { continue };
        for (name, _) in key.enum_values().flatten() {
            let command = key.get_value::<String, _>(&name).unwrap_or_default();
            let enabled = match registry::read(hive, APPROVED, &name) {
                Ok(Val::Binary(b)) => b.first().map_or(true, |x| x % 2 == 0),
                _ => true,
            };
            out.push(StartupItem { name, command, hive, enabled });
        }
    }
    out
}

/// Enables/disables a startup entry using the same mechanism as Task Manager (StartupApproved).
/// Returns (old, new) values for the backup journal.
pub fn set_startup(item: &StartupItem, enable: bool) -> Result<(Val, Val), String> {
    let old = registry::read(item.hive, APPROVED, &item.name)?;
    let mut bytes = match &old {
        Val::Binary(b) if b.len() == 12 => b.clone(),
        _ => vec![0u8; 12],
    };
    bytes[0] = if enable { 2 } else { 3 };
    let new = Val::Binary(bytes);
    registry::write(item.hive, APPROVED, &item.name, &new)?;
    Ok((old, new))
}
