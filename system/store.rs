//! App catalog backed by winget (Windows Package Manager).
use crate::util;

#[derive(Clone)]
pub struct StoreApp {
    pub name: String,
    pub id: String,
    pub version: String,
}

/// (category, display name, winget id). Ids are verified by winget at install time.
pub const CURATED: &[(&str, &str, &str)] = &[
    ("Browsers", "Mozilla Firefox", "Mozilla.Firefox"),
    ("Browsers", "Google Chrome", "Google.Chrome"),
    ("Browsers", "Brave", "Brave.Brave"),
    ("Browsers", "Opera", "Opera.Opera"),
    ("Gaming", "Steam", "Valve.Steam"),
    ("Gaming", "Epic Games Launcher", "EpicGames.EpicGamesLauncher"),
    ("Gaming", "GOG Galaxy", "GOG.Galaxy"),
    ("Gaming", "EA app", "ElectronicArts.EADesktop"),
    ("Gaming", "Ubisoft Connect", "Ubisoft.Connect"),
    ("Communication", "Discord", "Discord.Discord"),
    ("Communication", "Telegram Desktop", "Telegram.TelegramDesktop"),
    ("Communication", "Zoom", "Zoom.Zoom"),
    ("Communication", "Slack", "SlackTechnologies.Slack"),
    ("Media", "VLC media player", "VideoLAN.VLC"),
    ("Media", "Spotify", "Spotify.Spotify"),
    ("Media", "OBS Studio", "OBSProject.OBSStudio"),
    ("Media", "Audacity", "Audacity.Audacity"),
    ("Media", "HandBrake", "HandBrake.HandBrake"),
    ("Utilities", "7-Zip", "7zip.7zip"),
    ("Utilities", "Notepad++", "Notepad++.Notepad++"),
    ("Utilities", "Microsoft PowerToys", "Microsoft.PowerToys"),
    ("Utilities", "Everything (file search)", "voidtools.Everything"),
    ("Utilities", "ShareX", "ShareX.ShareX"),
    ("Utilities", "WinDirStat", "WinDirStat.WinDirStat"),
    ("Utilities", "Bitwarden", "Bitwarden.Bitwarden"),
    ("Development", "Git", "Git.Git"),
    ("Development", "Visual Studio Code", "Microsoft.VisualStudioCode"),
];

pub fn valid_query(q: &str) -> Result<(), String> {
    let ok = !q.is_empty()
        && q.len() <= 60
        && q.chars().next().map_or(false, |c| c.is_ascii_alphanumeric())
        && q.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '+'));
    if ok { Ok(()) } else { Err("Use letters, numbers, spaces and . - _ + only (max 60 characters).".into()) }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id.chars().next().map_or(false, |c| c.is_ascii_alphanumeric())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn col(header: &str, name: &str) -> Option<usize> {
    header.find(name).map(|b| header[..b].chars().count())
}

fn cut(row: &[char], from: usize, to: usize) -> String {
    let to = to.min(row.len());
    if from >= to { String::new() } else { row[from..to].iter().collect::<String>().trim().to_string() }
}

pub fn search(query: &str) -> Result<Vec<StoreApp>, String> {
    valid_query(query)?;
    let out = match util::run("winget.exe", &["search", "--query", query, "--accept-source-agreements"]) {
        Ok(o) => o,
        Err(e) if e.contains("No package found") => return Ok(vec![]),
        Err(e) if e.contains("program not found") || e.contains("cannot find") || e.contains("os error 2") => {
            return Err("winget was not found. Install 'App Installer' from the Microsoft Store.".into())
        }
        Err(e) => return Err(e),
    };
    let lines: Vec<&str> = out.lines().collect();
    let Some(h) = lines.iter().position(|l| col(l, "Id").is_some() && col(l, "Version").is_some() && l.trim_start().starts_with("Name")) else {
        return Ok(vec![]);
    };
    let (id_c, ver_c) = (col(lines[h], "Id").unwrap_or(0), col(lines[h], "Version").unwrap_or(0));
    let mut v = Vec::new();
    for l in lines.iter().skip(h + 1) {
        if l.trim().is_empty() || l.trim_start().starts_with("---") {
            continue;
        }
        let row: Vec<char> = l.chars().collect();
        let (name, id) = (cut(&row, 0, id_c), cut(&row, id_c, ver_c));
        let version = cut(&row, ver_c, row.len()).split_whitespace().next().unwrap_or("").to_string();
        if valid_id(&id) && !name.is_empty() {
            v.push(StoreApp { name, id, version });
        }
        if v.len() >= 30 {
            break;
        }
    }
    Ok(v)
}

pub fn install(id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("invalid package id".into());
    }
    util::run(
        "winget.exe",
        &["install", "--id", id, "-e", "--silent", "--accept-package-agreements", "--accept-source-agreements"],
    )
    .map(|_| ())
}
