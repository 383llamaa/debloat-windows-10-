use crate::util;

pub const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

pub fn valid_guid(g: &str) -> bool {
    g.len() == 36 && g.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

pub fn active() -> Result<String, String> {
    let o = util::run("powercfg.exe", &["/getactivescheme"])?;
    o.split_whitespace()
        .find(|t| valid_guid(t))
        .map(|s| s.to_string())
        .ok_or_else(|| "could not parse the active power scheme".to_string())
}

pub fn set(guid: &str) -> Result<(), String> {
    if !valid_guid(guid) {
        return Err("invalid power plan id".into());
    }
    let list = util::run("powercfg.exe", &["/list"])?;
    if !list.to_ascii_lowercase().contains(&guid.to_ascii_lowercase()) {
        return Err("that power plan is not available on this PC".into());
    }
    util::run("powercfg.exe", &["/setactive", guid]).map(|_| ())
}
