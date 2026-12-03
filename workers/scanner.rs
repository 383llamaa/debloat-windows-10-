use super::Msg;
use crate::{
    logging,
    system::{applications, services},
};

pub fn scan_apps(send: &dyn Fn(Msg)) {
    logging::info("Application scan started");
    let r = applications::scan();
    match &r {
        Ok((v, w)) => {
            logging::info(&format!("Application scan finished: {} packages", v.len()));
            if let Some(w) = w {
                logging::warn(w);
            }
        }
        Err(e) => logging::error(&format!("Application scan failed: {e}")),
    }
    send(Msg::Apps(r));
}

pub fn scan_services(send: &dyn Fn(Msg)) {
    logging::info("Service scan started");
    let r = services::list();
    match &r {
        Ok(v) => logging::info(&format!("Service scan finished: {} services", v.len())),
        Err(e) => logging::error(&format!("Service scan failed: {e}")),
    }
    send(Msg::Services(r));
}

pub fn search_store(query: &str, send: &dyn Fn(Msg)) {
    logging::info(&format!("App catalog search: {query}"));
    let r = crate::system::store::search(query);
    if let Err(e) = &r {
        logging::error(&format!("App search failed: {e}"));
    }
    send(Msg::Store(r));
}
