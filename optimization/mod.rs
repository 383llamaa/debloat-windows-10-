//! Catalog of every change the tool can make, and the presets built from it.
use crate::system::{
    applications::{AppItem, Safety},
    power,
    registry::{self, Hive, Val},
    services::{self, Service},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cat {
    Privacy,
    Performance,
    Gaming,
    Services,
}

pub enum Action {
    Dword { hive: Hive, path: &'static str, name: &'static str, value: u32 },
    Service { name: &'static str, mode: &'static str },
    Power { guid: &'static str },
}

pub struct Tweak {
    pub id: &'static str,
    pub cat: Cat,
    pub title: &'static str,
    pub desc: &'static str,
    pub effect: &'static str,
    pub admin: bool,
    pub action: Action,
}

macro_rules! reg {
    ($id:expr, $cat:expr, $t:expr, $d:expr, $e:expr, $adm:expr, $h:expr, $p:expr, $n:expr, $v:expr) => {
        Tweak { id: $id, cat: $cat, title: $t, desc: $d, effect: $e, admin: $adm,
                action: Action::Dword { hive: $h, path: $p, name: $n, value: $v } }
    };
}
macro_rules! svc {
    ($id:expr, $t:expr, $d:expr, $e:expr, $n:expr, $m:expr) => {
        Tweak { id: $id, cat: Cat::Services, title: $t, desc: $d, effect: $e, admin: true,
                action: Action::Service { name: $n, mode: $m } }
    };
}

use Cat::*;
use Hive::{Hkcu, Hklm};

pub static TWEAKS: &[Tweak] = &[
    reg!("priv.telemetry", Privacy, "Limit diagnostic data to required level",
        "Sets the diagnostic data policy to the Basic/Required level.",
        "Microsoft receives less diagnostic data; some feedback and Insider features may be limited.",
        true, Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 1),
    reg!("priv.adid", Privacy, "Turn off advertising ID",
        "Stops apps from using your advertising ID for cross-app ads.",
        "Ads in apps become less personalised. No functional loss.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0),
    reg!("priv.tailored", Privacy, "Turn off tailored experiences",
        "Stops Windows using diagnostic data for personalised tips and ads.",
        "Fewer personalised suggestions.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0),
    reg!("priv.apptrack", Privacy, "Stop app launch tracking",
        "Windows stops tracking which apps you launch to improve Start and search results.",
        "Start menu 'most used' ordering may become less accurate.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", 0),
    reg!("priv.activity_pub", Privacy, "Disable activity history publishing",
        "Policy: do not publish user activities (Timeline).",
        "Timeline / activity history will not be recorded.",
        true, Hklm, r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", 0),
    reg!("priv.activity_up", Privacy, "Disable activity history upload",
        "Policy: do not upload user activities to Microsoft.",
        "Activity history is not synced between devices.",
        true, Hklm, r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", 0),
    reg!("priv.suggest_start", Privacy, "Hide Start menu suggestions",
        "Turns off suggested apps in Start.",
        "No promoted apps in Start.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SystemPaneSuggestionsEnabled", 0),
    reg!("priv.suggest_tips", Privacy, "Turn off tips and suggestions notifications",
        "Stops 'get tips, tricks and suggestions' notifications.",
        "Fewer Windows tip notifications.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338389Enabled", 0),
    reg!("perf.bgapps", Performance, "Disable background apps (current user)",
        "Prevents Store apps from running in the background by default.",
        "Some apps will not update live tiles or notify until opened.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", 1),
    reg!("perf.transparency", Performance, "Turn off transparency effects",
        "Disables acrylic/transparency in Start, taskbar and windows.",
        "Flatter look; slightly lower GPU use. Effect is not measured by this tool.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", 0),
    reg!("perf.taskbaranim", Performance, "Turn off taskbar animations",
        "Disables taskbar button animations (applies after Explorer restarts / sign-in).",
        "Taskbar feels snappier; less visual polish.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarAnimations", 0),
    Tweak { id: "perf.power", cat: Performance, title: "Use High performance power plan",
        desc: "Activates the High performance plan if it exists on this PC.",
        effect: "Higher power draw and heat; battery life is reduced on laptops.",
        admin: false, action: Action::Power { guid: power::HIGH_PERFORMANCE } },
    reg!("game.mode", Gaming, "Enable Game Mode",
        "Lets Windows prioritise the foreground game.",
        "Behaviour varies by game; benefits are not guaranteed.",
        false, Hkcu, r"Software\Microsoft\GameBar", "AutoGameModeEnabled", 1),
    reg!("game.allowmode", Gaming, "Allow Game Mode automatically",
        "Companion setting for Game Mode.",
        "See Game Mode.",
        false, Hkcu, r"Software\Microsoft\GameBar", "AllowAutoGameMode", 1),
    reg!("game.dvr", Gaming, "Turn off background recording (GameDVR)",
        "Disables the Game DVR capture subsystem.",
        "Background clip recording ('Record that') stops working.",
        false, Hkcu, r"System\GameConfigStore", "GameDVR_Enabled", 0),
    reg!("game.capture", Gaming, "Turn off app capture",
        "Disables Windows app capture while playing.",
        "Game Bar captures of apps/games are unavailable.",
        false, Hkcu, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 0),
    reg!("game.nexus", Gaming, "Stop controller opening Game Bar",
        "Controller Guide button no longer launches Game Bar.",
        "Game Bar must be opened with Win+G.",
        false, Hkcu, r"Software\Microsoft\GameBar", "UseNexusForGameBarEnabled", 0),
    Tweak { id: "game.power", cat: Gaming, title: "Use High performance power plan",
        desc: "Activates the High performance plan if it exists on this PC.",
        effect: "Higher power draw and heat.",
        admin: false, action: Action::Power { guid: power::HIGH_PERFORMANCE } },
    svc!("svc.diagtrack", "Disable Connected User Experiences and Telemetry (DiagTrack)",
        "Service that collects and sends diagnostic data.",
        "Telemetry stops; Windows Update is not affected.", "DiagTrack", "disabled"),
    svc!("svc.dmwap", "Disable WAP Push Message Routing (dmwappushservice)",
        "Routes WAP push messages used by telemetry/device management.",
        "Mobile-device management push messages stop.", "dmwappushservice", "disabled"),
    svc!("svc.maps", "Disable Downloaded Maps Manager",
        "Only used by the Maps app and offline maps.",
        "Offline maps will not update.", "MapsBroker", "disabled"),
    svc!("svc.retaildemo", "Disable Retail Demo service",
        "Only used in store demo mode.",
        "None on normal PCs.", "RetailDemo", "disabled"),
    svc!("svc.fax", "Disable Fax service",
        "Only needed to send/receive faxes.",
        "Windows Fax and Scan can no longer fax.", "Fax", "disabled"),
];

pub fn find(id: &str) -> Option<&'static Tweak> {
    TWEAKS.iter().find(|t| t.id == id)
}

/// Some(true/false) for registry tweaks; None where state needs a slow process call.
pub fn is_applied(t: &Tweak) -> Option<bool> {
    match &t.action {
        Action::Dword { hive, path, name, value } => {
            registry::read(*hive, path, name).ok().map(|v| v == Val::Dword(*value))
        }
        _ => None,
    }
}

pub struct Preset {
    pub name: &'static str,
    pub desc: &'static str,
    pub ids: &'static [&'static str],
    pub remove_apps: bool,
    pub notes: &'static [&'static str],
}

pub static PRESETS: &[Preset] = &[
    Preset {
        name: "Everyday",
        desc: "Normal desktop use. Keeps Windows functionality intact, trims background activity and applies safe privacy settings.",
        ids: &["priv.adid", "priv.tailored", "priv.suggest_start", "priv.suggest_tips", "priv.apptrack", "perf.bgapps", "svc.retaildemo", "svc.fax"],
        remove_apps: false,
        notes: &["Startup applications are not changed automatically; review them under Optimization > Performance."],
    },
    Preset {
        name: "Gaming",
        desc: "Gaming PCs. Configures Game Mode, disables background recording and uses the High performance power plan. Networking, audio and GPU services are never touched.",
        ids: &["game.mode", "game.allowmode", "game.dvr", "game.capture", "game.nexus", "game.power", "perf.bgapps"],
        remove_apps: false,
        notes: &["Startup applications are not changed automatically; review them under Optimization > Performance.", "Gaming results vary by game and hardware; no gain is promised."],
    },
    Preset {
        name: "Performance",
        desc: "Reduces optional resource use: background apps, visual effects, High performance plan, and removes 'Recommended removal' bundled apps for your user.",
        ids: &["perf.bgapps", "perf.transparency", "perf.taskbaranim", "perf.power", "svc.maps"],
        remove_apps: true,
        notes: &["App removal needs an application scan first.", "Startup applications are not changed automatically; review them under Optimization > Performance."],
    },
    Preset {
        name: "Privacy",
        desc: "Reduces optional data collection. Windows Update and Defender are untouched.",
        ids: &["priv.telemetry", "priv.adid", "priv.tailored", "priv.apptrack", "priv.activity_pub", "priv.activity_up", "priv.suggest_start", "priv.suggest_tips", "svc.diagtrack", "svc.dmwap"],
        remove_apps: false,
        notes: &[],
    },
];

#[derive(Default, Clone)]
pub struct Preview {
    pub settings: Vec<String>,
    pub services: Vec<String>,
    pub power: Vec<String>,
    pub apps: Vec<String>,
    pub consequences: Vec<String>,
    pub notes: Vec<String>,
    pub total: usize,
}

pub fn preview(ids: &[&str], remove_apps: bool, apps: &[AppItem], scanned: bool, svcs: &[Service]) -> Preview {
    let mut p = Preview::default();
    for id in ids {
        let Some(t) = find(id) else { continue };
        let mut counted = true;
        match &t.action {
            Action::Dword { hive, path, name, value } => {
                let cur = registry::read(*hive, path, name).map(|v| v.show()).unwrap_or_else(|e| format!("unreadable ({e})"));
                if cur == value.to_string() {
                    counted = false;
                }
                p.settings.push(format!("{} - {}\\{} : {} -> {}{}", t.title, hive.short(), name, cur, value, if counted { "" } else { "  (already set)" }));
            }
            Action::Service { name, mode } => {
                let cur = svcs.iter().find(|s| s.name.eq_ignore_ascii_case(name)).map(|s| s.start.clone()).unwrap_or_else(|| "current type unknown (scan services)".into());
                p.services.push(format!("{} : {} -> {}", name, cur, services::mode_label(mode)));
            }
            Action::Power { guid } => {
                let _ = guid;
                p.power.push(format!("{} (if available on this PC)", t.title));
            }
        }
        if counted {
            p.total += 1;
            if !p.consequences.iter().any(|c| c == t.effect) {
                p.consequences.push(t.effect.to_string());
            }
        }
    }
    if remove_apps {
        if scanned {
            for a in apps.iter().filter(|a| a.safety == Safety::Recommended && a.full_name.is_some()) {
                p.apps.push(a.name.clone());
                p.total += 1;
            }
            if p.apps.is_empty() {
                p.notes.push("No 'Recommended removal' apps were found.".into());
            } else {
                p.consequences.push("Removed apps are NOT automatically restorable; reinstall them from the Microsoft Store if needed.".into());
            }
        } else {
            p.notes.push("Scan applications (Debloat tab) to include app removal in this preview.".into());
        }
    }
    p.consequences.push("Registry values and service types are journaled and can be restored with Undo.".into());
    p
}
