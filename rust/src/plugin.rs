// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! AES70 plugs in /api/aes70 and starts its server on :9018.

use serde_json::json;
use wbs_plugin::reply::loads_object;
use wbs_plugin::{json_reply, Plugin, RouteResult};

struct Aes70;

impl Plugin for Aes70 {
    wbs_plugin::endpoints!();
    fn name(&self) -> &'static str {
        "aes70"
    }
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        vec![wbs_plugin::Device {
            id: "server".into(),
            label: "AES70 DEVICE".into(),
            kind: "aes70-device".into(),
            on: crate::serving().is_some(),
            endpoints: vec!["/api/aes70#control".into()],
            extra: json!({"port": crate::port(), "control": crate::control(), "controllers": crate::server::connected()}),
            ..Default::default()
        }]
    }
    fn start(&self) {
        crate::start();
    }
    fn get(&self, path: &str, query: &str) -> Option<RouteResult> {
        match path {
            "/api/aes70" => Some(Ok(json_reply(&crate::status()))),
            "/api/aes70/objects" => {
                let filter = query.split('&').find_map(|pair| pair.strip_prefix("filter=")).unwrap_or("");
                Some(Ok(json_reply(&crate::objects(&filter.replace("%2F", "/")))))
            }
            _ => None,
        }
    }
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        (path == "/api/aes70").then(|| {
            loads_object(body).map(|request| {
                if let Some(on) = request.get("control").and_then(|value| value.as_bool()) {
                    crate::set_control(on);
                }
                json_reply(&crate::status())
            })
        })
    }
}

/// Plug AES70 into the host.
pub fn plug() {
    wbs_plugin::register(&Aes70);
    wbs_plugin::params::declare(vec![wbs_plugin::params::Parameter::boolean("aes70", "aes70/control", "AES70 · CONTROL").read("/api/aes70", "/control")]);
}
