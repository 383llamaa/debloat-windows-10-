//! Change journal: every modification is recorded before/after so it can be undone.
use crate::system::{
    power,
    registry::{self, Hive, Val},
    services,
};
use crate::util;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Entry {
    Reg { hive: Hive, path: String, name: String, old: Val, new: Val },
    Service { name: String, old_start: String, new_start: String },
    Power { old_guid: String, new_guid: String },
    AppRemoved { name: String, package: String },
}

impl Entry {
    pub fn describe(&self) -> String {
        match self {
            Entry::Reg { hive, path, name, old, new } => {
                format!("{}\\{}\\{}: {} -> {}", hive.short(), path, name, old.show(), new.show())
            }
            Entry::Service { name, old_start, new_start } => format!("Service {name}: {old_start} -> {new_start}"),
            Entry::Power { old_guid, new_guid } => format!("Power plan: {old_guid} -> {new_guid}"),
            Entry::AppRemoved { name, .. } => format!("Removed app {name} (NOT reversible - reinstall from the Store)"),
        }
    }

    pub fn reversible(&self) -> bool {
        !matches!(self, Entry::AppRemoved { .. })
    }

    fn revert(&self) -> Result<(), String> {
        match self {
            Entry::Reg { hive, path, name, old, .. } => registry::write(*hive, path, name, old),
            Entry::Service { name, old_start, .. } => services::set_start(name, "", old_start),
            Entry::Power { old_guid, .. } => power::set(old_guid),
            Entry::AppRemoved { .. } => Ok(()),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Session {
    pub id: String,
    pub time: String,
    pub label: String,
    pub entries: Vec<Entry>,
    pub undone: bool,
}

impl Session {
    pub fn new(label: &str) -> Self {
        Session { id: util::now_id(), time: util::timestamp(), label: label.to_string(), entries: vec![], undone: false }
    }
    pub fn has_reversible(&self) -> bool {
        self.entries.iter().any(|e| e.reversible())
    }
}

#[derive(Clone)]
pub struct Manager {
    dir: PathBuf,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.chars().all(|c| c.is_ascii_digit())
}

impl Manager {
    pub fn new(base: &PathBuf) -> Self {
        let dir = base.join("backups");
        let _ = fs::create_dir_all(&dir);
        Manager { dir }
    }

    pub fn save(&self, s: &Session) -> Result<(), String> {
        if !valid_id(&s.id) {
            return Err("invalid session id".into());
        }
        let j = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
        fs::write(self.dir.join(format!("{}.json", s.id)), j).map_err(|e| e.to_string())
    }

    pub fn load(&self, id: &str) -> Result<Session, String> {
        if !valid_id(id) {
            return Err("invalid session id".into());
        }
        let t = fs::read_to_string(self.dir.join(format!("{id}.json"))).map_err(|e| e.to_string())?;
        serde_json::from_str(&t).map_err(|e| e.to_string())
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Session> {
        let mut v: Vec<Session> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().map_or(false, |x| x == "json"))
            .filter_map(|e| fs::read_to_string(e.path()).ok())
            .filter_map(|t| serde_json::from_str::<Session>(&t).ok())
            .collect();
        v.sort_by(|a, b| b.id.cmp(&a.id));
        v
    }

    pub fn latest_undoable(&self) -> Option<Session> {
        self.list().into_iter().find(|s| !s.undone && s.has_reversible())
    }

    /// Reverts every reversible entry (newest first). Returns (reverted, problems).
    pub fn restore(&self, id: &str) -> Result<(usize, Vec<String>), String> {
        let mut s = self.load(id)?;
        if s.undone {
            return Err("this operation was already restored".into());
        }
        let (mut ok, mut problems) = (0usize, Vec::new());
        for e in s.entries.iter().rev() {
            if !e.reversible() {
                problems.push(format!("Not reversible: {}", e.describe()));
                continue;
            }
            match e.revert() {
                Ok(()) => ok += 1,
                Err(err) => problems.push(format!("{}: {err}", e.describe())),
            }
        }
        if !problems.iter().any(|p| !p.starts_with("Not reversible")) {
            s.undone = true;
            self.save(&s)?;
        }
        Ok((ok, problems))
    }

    pub fn export(&self, dest: &str) -> Result<usize, String> {
        let all = self.list();
        let j = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
        fs::write(dest, j).map_err(|e| e.to_string())?;
        Ok(all.len())
    }

    pub fn import(&self, src: &str) -> Result<usize, String> {
        let t = fs::read_to_string(src).map_err(|e| e.to_string())?;
        let list: Vec<Session> = serde_json::from_str(&t).map_err(|e| format!("not a valid backup file: {e}"))?;
        let mut n = 0;
        for s in list {
            if !valid_id(&s.id) || self.dir.join(format!("{}.json", s.id)).exists() {
                continue;
            }
            self.save(&s)?;
            n += 1;
        }
        Ok(n)
    }
}
