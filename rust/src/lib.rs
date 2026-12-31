// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! AES70, the Audio Engineering Society's standard for the control of media devices (its model is OCA, Open Control
//! Architecture): the Tap as an AES70 device.
//!
//! Every parameter of every module (the Tap's parameter registry) is one object, over OCP.1 (Open Control Protocol 1)
//! on TCP (Transmission Control Protocol) :9018 (WBS_AES70_PORT), announced as `_oca._tcp`. The Tap receives each
//! Set and transmits each change to the subscribers. Writes work only while CONTROL is on (on by default; a saved
//! choice in aes70.json beside the log wins). Served on every interface while the install profile announces, else on
//! this machine only.
//!
//!   GET  /api/aes70   {port, serving, local_only, control, objects, modules, controllers}
//!   GET  /api/aes70/objects?filter=words   {total, objects: [{number, path, class, value}]} (the first 300 that match)
//!   POST /api/aes70   {"control": true or false}

mod plugin;
mod server;
pub mod tree;
pub mod wire;
pub use plugin::plug;

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use wbs_common::bind::Binding;

pub(crate) fn lock<Guarded>(mutex: &Mutex<Guarded>) -> MutexGuard<'_, Guarded> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The port: WBS_AES70_PORT, else 9018.
pub fn port() -> u16 {
    std::env::var("WBS_AES70_PORT").ok().and_then(|value| value.trim().parse().ok()).unwrap_or(9018)
}

fn save_path() -> std::path::PathBuf {
    wbs_log::log_path().with_file_name("aes70.json")
}

fn control_flag() -> &'static AtomicBool {
    static CONTROL: OnceLock<AtomicBool> = OnceLock::new();
    CONTROL.get_or_init(|| {
        let saved: Value = std::fs::read_to_string(save_path()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
        AtomicBool::new(saved["control"].as_bool().unwrap_or(true))
    })
}

/// CONTROL: a Set works only while it is on.
pub fn control() -> bool {
    control_flag().load(Ordering::Relaxed)
}

fn set_control(on: bool) {
    control_flag().store(on, Ordering::Relaxed);
    if let Err(error) = std::fs::write(save_path(), json!({"control": on}).to_string()) {
        wbs_log::warn("AES70", &format!("save {}: {error}", save_path().display()));
    }
}

static SERVING: OnceLock<Arc<Binding>> = OnceLock::new();

/// (port, this machine only) while served.
fn serving() -> Option<(u16, bool)> {
    SERVING.get().and_then(|binding| binding.served())
}

/// Binds the port, serves, and announces. A taken port is tried again.
fn start() {
    let local = !wbs_common::profile::lan("aes70", Some("WBS_AES70_LIVE"));
    let port = port();
    let address = if local { "127.0.0.1" } else { "0.0.0.0" };
    let _ = SERVING.set(wbs_common::bind::keep_bound_every(
        wbs_common::bind::RETRY,
        "AES70",
        "AES70",
        port,
        local,
        move || std::net::TcpListener::bind((address, port)),
        move |listener| {
            std::thread::Builder::new().name("aes70-server".into()).spawn(move || server::serve(listener)).ok();
            wbs_log::information("AES70", &format!("OCP.1 on {address}:{port}"));
            if !local {
                announce(port);
            }
        },
    ));
}

/// Announces the device by Bonjour, so that controllers find it.
fn announce(port: u16) {
    static DAEMON: OnceLock<Option<mdns_sd::ServiceDaemon>> = OnceLock::new();
    let Some(daemon) = DAEMON.get_or_init(|| mdns_sd::ServiceDaemon::new().ok()) else { return };
    let name = format!("Ward-Beck Audio Tap {}", wbs_sdp::host_name());
    let properties = [("txtvers", "1"), ("protovers", "1")];
    match mdns_sd::ServiceInfo::new("_oca._tcp.local.", &name, &wbs_sdp::mdns_host(), wbs_net::host_ip_version_4().to_string(), port, &properties[..]) {
        Ok(information) => {
            if let Err(error) = daemon.register(information) {
                wbs_log::warn("AES70", &format!("Bonjour: {error}"));
            }
        }
        Err(error) => wbs_log::warn("AES70", &format!("Bonjour: {error}")),
    }
}

fn status() -> Value {
    let tree = server::current_tree();
    json!({
        "port": serving().map(|served| served.0).unwrap_or_else(port),
        "serving": serving().is_some(),
        "local_only": serving().map(|served| served.1),
        "control": control(),
        "objects": tree.parameters.len(),
        "modules": tree.modules.len(),
        "controllers": server::connected(),
    })
}

/// The objects whose path holds `filter`: the first 300, with their value now.
fn objects(filter: &str) -> Value {
    let tree = server::current_tree();
    let mut paths: Vec<(&String, &u32)> = tree.numbers.iter().filter(|(path, _)| path.contains(filter)).collect();
    paths.sort();
    let shown: Vec<Value> = paths
        .iter()
        .take(300)
        .map(|(path, number)| {
            let class: Vec<String> = tree::class_of(&tree.parameters[*number].kind).iter().map(u16::to_string).collect();
            let value = wbs_plugin::params::find_served(path).map_or(Value::Null, |entry| entry.value);
            json!({"number": number, "path": path, "class": class.join("."), "value": value})
        })
        .collect();
    json!({"total": paths.len(), "objects": shown})
}

/// Serves a listener that the caller bound, without the announcement. Why: the example device and the tests.
pub fn serve_on(listener: std::net::TcpListener) {
    server::serve(listener);
}
