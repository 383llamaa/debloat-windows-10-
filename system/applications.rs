use crate::util;
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Microsoft,
    Xbox,
    Entertainment,
    Communication,
    Productivity,
    Other,
}
impl Category {
    pub const ALL: [Category; 6] = [
        Category::Microsoft,
        Category::Xbox,
        Category::Entertainment,
        Category::Communication,
        Category::Productivity,
        Category::Other,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Category::Microsoft => "Microsoft Apps",
            Category::Xbox => "Xbox Apps",
            Category::Entertainment => "Entertainment",
            Category::Communication => "Communication",
            Category::Productivity => "Productivity",
            Category::Other => "Other Applications",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Safety {
    Recommended,
    Optional,
    Advanced,
    Locked,
}
impl Safety {
    pub fn label(self) -> &'static str {
        match self {
            Safety::Recommended => "Recommended removal",
            Safety::Optional => "Optional removal",
            Safety::Advanced => "Advanced removal",
            Safety::Locked => "Protected",
        }
    }
}

#[derive(Clone)]
pub struct AppItem {
    pub name: String,
    pub full_name: Option<String>,
    pub prov_name: Option<String>,
    pub publisher: String,
    pub category: Category,
    pub safety: Safety,
    pub selected: bool,
    pub hay: String,
}

#[derive(Deserialize)]
struct RawPkg {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "PackageFullName")]
    full: Option<String>,
    #[serde(rename = "Publisher")]
    publisher: Option<String>,
    #[serde(rename = "NonRemovable")]
    non_removable: Option<bool>,
    #[serde(rename = "IsFramework")]
    framework: Option<bool>,
}
#[derive(Deserialize)]
struct RawProv {
    #[serde(rename = "DisplayName")]
    name: Option<String>,
    #[serde(rename = "PackageName")]
    package: Option<String>,
}

/// Packages that are never offered for removal.
const LOCKED: &[&str] = &[
    "shellexperiencehost", "startmenuexperiencehost", "windowsstore", "storepurchaseapp", "vclibs",
    "net.native", "ui.xaml", "desktopappinstaller", "sechealthui", "securityassessment", "immersivecontrolpanel",
    "cloudexperiencehost", "aad.brokerplugin", "lockapp", "win32webviewhost", "accountscontrol",
    "captureepicker", "capturepicker", "narratorquickstart", "oobenetworkconnectionflow", "peopleexperiencehost",
    "apprep.chxapp", "assignedaccesslockapp", "parentalcontrols", "xgpuejectdialog", "bioenrollment",
    "creddialoghost", "ecapp", "filepicker", "pinningconfirmationdialog", "asynctextservice",
    "microsoftedge", "windows.search", "windows.cbspreview", "windows.contentdeliverymanager",
    "windows.photos", "windowsnotepad", "microsoft.windows.", "windowsterminal", "directx", "vp9videoextensions",
    "webpimageextension", "heifimageextension", "hevcvideoextension", "webmediaextensions",
];

use Category::*;
use Safety::*;
const CATALOG: &[(&str, Category, Safety)] = &[
    ("bingnews", Microsoft, Recommended),
    ("bingweather", Microsoft, Recommended),
    ("bingfinance", Microsoft, Recommended),
    ("bingsports", Microsoft, Recommended),
    ("gethelp", Microsoft, Recommended),
    ("getstarted", Microsoft, Recommended),
    ("windowsfeedbackhub", Microsoft, Recommended),
    ("3dviewer", Microsoft, Recommended),
    ("3dbuilder", Microsoft, Recommended),
    ("print3d", Microsoft, Recommended),
    ("mixedreality", Microsoft, Recommended),
    ("oneconnect", Microsoft, Recommended),
    ("windowsmaps", Microsoft, Optional),
    ("windowscalculator", Microsoft, Optional),
    ("windowscamera", Microsoft, Optional),
    ("windowsalarms", Microsoft, Optional),
    ("windowssoundrecorder", Microsoft, Optional),
    ("screensketch", Microsoft, Optional),
    ("paint", Microsoft, Optional),
    ("wallet", Microsoft, Optional),
    ("microsoftofficehub", Productivity, Recommended),
    ("onenote", Productivity, Optional),
    ("stickynotes", Productivity, Optional),
    ("todos", Productivity, Optional),
    ("office.sway", Productivity, Optional),
    ("powerautomate", Productivity, Optional),
    ("microsoft.people", Communication, Recommended),
    ("skypeapp", Communication, Recommended),
    ("windowscommunicationsapps", Communication, Optional),
    ("yourphone", Communication, Optional),
    ("teams", Communication, Optional),
    ("zunemusic", Entertainment, Optional),
    ("zunevideo", Entertainment, Optional),
    ("solitairecollection", Entertainment, Recommended),
    ("clipchamp", Entertainment, Optional),
    ("disney", Entertainment, Recommended),
    ("spotify", Entertainment, Recommended),
    ("netflix", Entertainment, Recommended),
    ("tiktok", Entertainment, Recommended),
    ("candycrush", Entertainment, Recommended),
    ("king.com", Entertainment, Recommended),
    ("facebook", Communication, Recommended),
    ("instagram", Communication, Recommended),
    ("twitter", Communication, Recommended),
    ("xbox.tcui", Xbox, Advanced),
    ("xboxidentityprovider", Xbox, Advanced),
    ("xboxgameoverlay", Xbox, Advanced),
    ("xboxgamingoverlay", Xbox, Advanced),
    ("xboxspeechtotextoverlay", Xbox, Advanced),
    ("gamingapp", Xbox, Advanced),
    ("xboxapp", Xbox, Optional),
];

fn classify(name: &str, publisher: &str, locked_flag: bool) -> (Category, Safety) {
    let n = name.to_ascii_lowercase();
    if locked_flag || LOCKED.iter().any(|k| n.contains(k)) {
        let cat = if publisher.contains("Microsoft") { Microsoft } else { Other };
        return (cat, Locked);
    }
    if let Some((_, c, s)) = CATALOG.iter().find(|(k, _, _)| n.contains(k)) {
        return (*c, *s);
    }
    if n.contains("xbox") {
        return (Xbox, Advanced);
    }
    if publisher.contains("Microsoft") {
        (Microsoft, Advanced)
    } else {
        (Other, Advanced)
    }
}

fn cn(publisher: &str) -> String {
    publisher
        .split(',')
        .find_map(|p| p.trim().strip_prefix("CN="))
        .unwrap_or(publisher)
        .trim_matches('"')
        .to_string()
}

fn parse<T: for<'de> Deserialize<'de>>(j: &str) -> Result<Vec<T>, String> {
    let t = j.trim();
    if t.is_empty() {
        return Ok(vec![]);
    }
    serde_json::from_str(t).map_err(|e| format!("could not parse package list: {e}"))
}

/// Returns the combined installed + provisioned package list and an optional warning.
pub fn scan() -> Result<(Vec<AppItem>, Option<String>), String> {
    let j = util::ps(
        "ConvertTo-Json -InputObject @(Get-AppxPackage | Select-Object Name,PackageFullName,Publisher,NonRemovable,IsFramework)",
    )?;
    let pk: Vec<RawPkg> = parse(&j)?;
    let (prov, warn): (Vec<RawProv>, Option<String>) = match util::ps(
        "ConvertTo-Json -InputObject @(Get-AppxProvisionedPackage -Online | Select-Object DisplayName,PackageName)",
    ) {
        Ok(j) => (parse(&j).unwrap_or_default(), None),
        Err(e) => (vec![], Some(format!("Provisioned packages unavailable (administrator rights needed): {e}"))),
    };

    let mut out: Vec<AppItem> = Vec::new();
    for p in &pk {
        let (Some(name), Some(full)) = (&p.name, &p.full) else { continue };
        let publisher = cn(p.publisher.as_deref().unwrap_or(""));
        let flag = p.framework.unwrap_or(false) || p.non_removable.unwrap_or(false);
        let (category, safety) = classify(name, &publisher, flag);
        let prov_name = prov
            .iter()
            .find(|r| r.name.as_deref() == Some(name.as_str()))
            .and_then(|r| r.package.clone());
        out.push(mk(name.clone(), Some(full.clone()), prov_name, publisher, category, safety));
    }
    for r in &prov {
        let (Some(name), Some(package)) = (&r.name, &r.package) else { continue };
        if pk.iter().any(|p| p.name.as_deref() == Some(name.as_str())) {
            continue;
        }
        let (category, safety) = classify(name, "", false);
        out.push(mk(name.clone(), None, Some(package.clone()), String::new(), category, safety));
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    out.dedup_by(|a, b| a.full_name.is_some() && a.full_name == b.full_name);
    Ok((out, warn))
}

fn mk(name: String, full: Option<String>, prov: Option<String>, publisher: String, category: Category, safety: Safety) -> AppItem {
    let hay = format!("{} {} {}", name, publisher, full.as_deref().or(prov.as_deref()).unwrap_or("")).to_ascii_lowercase();
    AppItem { name, full_name: full, prov_name: prov, publisher, category, safety, selected: false, hay }
}

/// Removes the package for the current user and, optionally, the provisioned copy (new accounts).
pub fn remove(app: &AppItem, also_provisioned: bool) -> Result<(), String> {
    if app.safety == Safety::Locked {
        return Err(format!("{} is a protected component", app.name));
    }
    if let Some(f) = &app.full_name {
        if !util::safe_token(f) {
            return Err("unsafe package identifier".into());
        }
        util::ps(&format!("Remove-AppxPackage -Package '{f}'"))?;
    }
    if app.full_name.is_none() || also_provisioned {
        if let Some(p) = &app.prov_name {
            if !util::safe_token(p) {
                return Err("unsafe package identifier".into());
            }
            util::ps(&format!("Remove-AppxProvisionedPackage -Online -PackageName '{p}' | Out-Null"))?;
        }
    }
    Ok(())
}
