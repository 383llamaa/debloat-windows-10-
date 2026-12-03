pub mod optimizer;
pub mod scanner;

use crate::{
    system::{applications::AppItem, services::Service, store::StoreApp},
    util,
};
use eframe::egui;
use std::sync::mpsc::Sender;

pub enum Msg {
    Apps(Result<(Vec<AppItem>, Option<String>), String>),
    Services(Result<Vec<Service>, String>),
    Store(Result<Vec<StoreApp>, String>),
    Progress(f32, String),
    Done { ok: bool, text: String, profile: Option<String>, apps: bool, services: bool },
    Quit,
}

impl Msg {
    pub fn done(ok: bool, text: impl Into<String>) -> Msg {
        Msg::Done { ok, text: text.into(), profile: None, apps: false, services: false }
    }
}

/// Runs a job on a short-lived thread. The thread exits when the job returns,
/// so nothing keeps running while the app is idle.
pub fn spawn<F>(tx: Sender<Msg>, ctx: egui::Context, job: F)
where
    F: FnOnce(&dyn Fn(Msg)) + Send + 'static,
{
    let _ = std::thread::Builder::new().name("wintune-worker".into()).spawn(move || {
        let send = |m: Msg| {
            let _ = tx.send(m);
            ctx.request_repaint();
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&send)));
        if r.is_err() {
            crate::logging::error(&format!("worker panicked at {}", util::timestamp()));
            send(Msg::done(false, "Internal error in a background task. See LOGS.TXT."));
        }
    });
}
