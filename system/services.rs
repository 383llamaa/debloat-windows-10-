use crate::util;
use serde::Deserialize;

#[derive(Clone)]
pub struct Service {
    pub name: String,
    pub display: String,
    pub desc: String,
    pub state: String,
    pub start: String,
    pub locked: Option<&'static str>,
    pub hint: Option<&'static str>,
}

#[derive(Deserialize)]
struct Raw {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "DisplayName")]
    display: Option<String>,
    #[serde(rename = "Description")]
    desc: Option<String>,
    #[serde(rename = "State")]
    state: Option<String>,
    #[serde(rename = "StartMode")]
    start: Option<String>,
}

const PROTECTED: &[&str] = &[
    "wuauserv", "usosvc", "bits", "waasmedicsvc", "windefend", "wdnissvc", "wdfilter", "sense",
    "securityhealthservice", "wscsvc", "mpssvc", "bfe", "dhcp", "dnscache", "nsi", "netprofm",
    "nlasvc", "wlansvc", "lanmanworkstation", "lanmanserver", "audiosrv", "audioendpointbuilder",
    "rpcss", "rpceptmapper", "dcomlaunch", "eventlog", "eventsystem", "plugplay", "power",
    "profsvc", "cryptsvc", "trustedinstaller", "sppsvc", "winmgmt", "gpsvc", "schedule", "samss",
    "lsm", "staterepository", "usermanager", "themes", "shellhwdetection", "camsvc", "tokenbroker",
    "keyiso", "vaultsvc", "wlidsvc", "msiserver", "appinfo", "brokerinfrastructure", "coremessagingregistrar",
    "sysmain_never", "dps", "wpnservice", "wpnuserservice", "cdpsvc", "iphlpsvc", "netman", "ikeext",
    "tcpiphelper", "dosvc", "fontcache", "stisvc", "spooler_never",
];

pub fn protected_reason(name: &str, display: &str, start: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    let d = display.to_ascii_lowercase();
    if matches!(start, "Boot" | "System") {
        return Some("Boot/system-start service");
    }
    if PROTECTED.contains(&n.as_str()) {
        return Some("Critical Windows service (update, security, networking, audio or core OS)");
    }
    if n.contains("defender") || n.contains("security") || n.starts_with("wd") {
        return Some("Windows security component");
    }
    if ["nvidia", "amd ", "radeon", "intel", "realtek"].iter().any(|v| d.contains(v)) || n.starts_with("nv") && n.contains("display") {
        return Some("Graphics/audio/network driver component");
    }
    if n.starts_with("rpc") || n.starts_with("net") || n.starts_with("lan") {
        return Some("Networking/RPC service");
    }
    None
}

pub fn hint(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "diagtrack" => "Connected User Experiences and Telemetry: diagnostic data collection. Commonly disabled for privacy.",
        "dmwappushservice" => "WAP push routing used by telemetry/device management. Commonly disabled for privacy.",
        "mapsbroker" => "Downloaded Maps Manager. Only needed for the Maps app / offline maps.",
        "retaildemo" => "Retail demo mode. Not needed on a normal PC.",
        "fax" => "Fax service. Not needed unless you send faxes.",
        "remoteregistry" => "Allows remote registry edits. Usually safe to keep disabled.",
        "xblauthmanager" | "xblgamesave" | "xboxnetapisvc" | "xboxgipsvc" => {
            "Xbox sign-in / save / networking. Disabling breaks Xbox app features and some games' cloud saves."
        }
        "sysmain" => "Superfetch/SysMain. Effect varies; can help on HDDs. Measure before changing.",
        "wersvc" => "Windows Error Reporting.",
        _ => return None,
    })
}

pub fn list() -> Result<Vec<Service>, String> {
    let j = util::ps(
        "ConvertTo-Json -InputObject @(Get-CimInstance Win32_Service | Select-Object Name,DisplayName,Description,State,StartMode)",
    )?;
    let raw: Vec<Raw> = serde_json::from_str(j.trim()).map_err(|e| format!("could not parse service list: {e}"))?;
    let mut v: Vec<Service> = raw
        .into_iter()
        .filter_map(|r| {
            let name = r.name?;
            let display = r.display.unwrap_or_default();
            let start = r.start.unwrap_or_default();
            Some(Service {
                locked: protected_reason(&name, &display, &start),
                hint: hint(&name),
                desc: r.desc.unwrap_or_default(),
                state: r.state.unwrap_or_default(),
                name,
                display,
                start,
            })
        })
        .collect();
    v.sort_by(|a, b| a.display.to_ascii_lowercase().cmp(&b.display.to_ascii_lowercase()));
    Ok(v)
}

pub const MODES: [&str; 4] = ["auto", "delayed-auto", "demand", "disabled"];

pub fn mode_label(m: &str) -> &'static str {
    match m {
        "auto" => "Automatic",
        "delayed-auto" => "Automatic (delayed)",
        "demand" => "Manual",
        "disabled" => "Disabled",
        _ => "?",
    }
}

/// Reads the exact startup type (including delayed start) for backup.
pub fn get_start(name: &str) -> Result<&'static str, String> {
    if !util::safe_token(name) {
        return Err("invalid service name".into());
    }
    let o = util::run("sc.exe", &["qc", name])?.to_ascii_uppercase();
    let line = o.lines().find(|l| l.contains("START_TYPE")).ok_or("no start type reported")?;
    if line.contains("DISABLED") {
        Ok("disabled")
    } else if line.contains("DEMAND_START") {
        Ok("demand")
    } else if line.contains("AUTO_START") {
        Ok(if line.contains("DELAYED") { "delayed-auto" } else { "auto" })
    } else {
        Err("boot/system services are not modified".into())
    }
}

pub fn set_start(name: &str, display: &str, mode: &str) -> Result<(), String> {
    if !util::safe_token(name) {
        return Err("invalid service name".into());
    }
    if !MODES.contains(&mode) {
        return Err("invalid startup mode".into());
    }
    if let Some(r) = protected_reason(name, display, "") {
        return Err(format!("{name} is protected: {r}"));
    }
    util::run("sc.exe", &["config", name, "start=", mode]).map(|_| ())
}
