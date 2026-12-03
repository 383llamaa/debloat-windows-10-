use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use winreg::{enums::*, RegKey, RegValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hive {
    Hkcu,
    Hklm,
}
impl Hive {
    pub fn short(self) -> &'static str {
        match self {
            Hive::Hkcu => "HKCU",
            Hive::Hklm => "HKLM",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Val {
    Missing,
    Dword(u32),
    Binary(Vec<u8>),
}
impl Val {
    pub fn show(&self) -> String {
        match self {
            Val::Missing => "(not set)".into(),
            Val::Dword(v) => v.to_string(),
            Val::Binary(b) => format!("binary[{}]", b.len()),
        }
    }
}

pub fn root(h: Hive) -> RegKey {
    RegKey::predef(match h {
        Hive::Hkcu => HKEY_CURRENT_USER,
        Hive::Hklm => HKEY_LOCAL_MACHINE,
    })
}

const ALLOWED: &[&str] = &["software\\", "system\\gameconfigstore"];

/// Only a small set of registry areas may ever be touched, including when
/// restoring from an imported backup file.
pub fn validate(path: &str, name: &str) -> Result<(), String> {
    let p = path.to_ascii_lowercase();
    if path.is_empty() || name.is_empty() || path.len() > 300 || name.len() > 200 {
        return Err("empty or oversized registry path/name".into());
    }
    if p.contains("..") || p.contains('/') || path.chars().chain(name.chars()).any(|c| c.is_control()) {
        return Err(format!("invalid characters in registry path: {path}"));
    }
    if !ALLOWED.iter().any(|a| p.starts_with(a)) {
        return Err(format!("registry path outside allowed areas: {path}"));
    }
    Ok(())
}

pub fn read(h: Hive, path: &str, name: &str) -> Result<Val, String> {
    validate(path, name)?;
    let key = match root(h).open_subkey_with_flags(path, KEY_READ) {
        Ok(k) => k,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Val::Missing),
        Err(e) => return Err(e.to_string()),
    };
    match key.get_raw_value(name) {
        Ok(v) => match v.vtype {
            REG_DWORD => {
                let b: [u8; 4] = v.bytes.get(..4).and_then(|s| s.try_into().ok()).ok_or("malformed DWORD")?;
                Ok(Val::Dword(u32::from_le_bytes(b)))
            }
            REG_BINARY => Ok(Val::Binary(v.bytes)),
            _ => Err("existing value has an unsupported type; refusing to modify it".into()),
        },
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Val::Missing),
        Err(e) => Err(e.to_string()),
    }
}

pub fn write(h: Hive, path: &str, name: &str, v: &Val) -> Result<(), String> {
    validate(path, name)?;
    match v {
        Val::Missing => match root(h).open_subkey_with_flags(path, KEY_SET_VALUE) {
            Ok(k) => match k.delete_value(name) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        },
        Val::Dword(d) => {
            let (k, _) = root(h).create_subkey_with_flags(path, KEY_SET_VALUE).map_err(|e| e.to_string())?;
            k.set_value(name, d).map_err(|e| e.to_string())
        }
        Val::Binary(b) => {
            let (k, _) = root(h).create_subkey_with_flags(path, KEY_SET_VALUE).map_err(|e| e.to_string())?;
            k.set_raw_value(name, &RegValue { bytes: b.clone(), vtype: REG_BINARY }).map_err(|e| e.to_string())
        }
    }
}
