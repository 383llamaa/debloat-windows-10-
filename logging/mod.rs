use std::{fs::OpenOptions, io::Write, path::PathBuf, sync::Mutex};

static LOG: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn init(dir: &PathBuf) {
    if let Ok(mut g) = LOG.lock() {
        *g = Some(dir.join("LOGS.TXT"));
    }
    info("Application startup");
}

pub fn path() -> Option<PathBuf> {
    LOG.lock().ok().and_then(|g| g.clone())
}

fn write(level: &str, msg: &str) {
    if let Some(p) = path() {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "[{}] {:5} {}", crate::util::timestamp(), level, msg);
        }
    }
}
pub fn info(m: &str) { write("INFO", m) }
pub fn warn(m: &str) { write("WARN", m) }
pub fn error(m: &str) { write("ERROR", m) }

pub fn tail(max_lines: usize) -> String {
    let Some(p) = path() else { return String::new() };
    let text = std::fs::read_to_string(p).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(max_lines)..].join("\n")
}
