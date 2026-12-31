// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! A small AES70 device with one parameter of each kind, for trying a controller without a Tap:
//! `cargo run -p wbs-aes70 --example demo_device` then `ward-beck-aes70 127.0.0.1 9118 list`.

use serde_json::{json, Value};
use std::sync::Mutex;
use wbs_plugin::params::{self, Parameter};
use wbs_plugin::{json_reply, Plugin, RouteResult};

static STATE: Mutex<Option<Value>> = Mutex::new(None);

fn state() -> Value {
    STATE.lock().unwrap().get_or_insert_with(|| json!({"level": 0.0, "on": false, "shape": "BELL", "name": "VOICE", "flattened": 0})).clone()
}

struct Demo;

impl Plugin for Demo {
    fn name(&self) -> &'static str {
        "demo"
    }
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        (path == "/api/demo").then(|| Ok(json_reply(&state())))
    }
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        (path == "/api/demo").then(|| {
            let mut now = state();
            if let Ok(Value::Object(change)) = serde_json::from_str(body) {
                for (key, value) in change {
                    now[key] = value;
                }
            }
            *STATE.lock().unwrap() = Some(now.clone());
            Ok(json_reply(&now))
        })
    }
}

fn main() -> std::io::Result<()> {
    wbs_plugin::register(&Demo);
    let parameter = |made: Parameter, key: &str| made.read("/api/demo", format!("/{key}")).write("/api/demo", format!("{{\"{key}\": $v}}"));
    params::declare(vec![
        parameter(Parameter::number("demo", "demo/level", "LEVEL", -60.0, 10.0, "dB", 0.1), "level"),
        parameter(Parameter::boolean("demo", "demo/on", "ON"), "on"),
        parameter(Parameter::options("demo", "demo/shape", "SHAPE", &["BELL", "SHELF"]), "shape"),
        parameter(Parameter::text("demo", "demo/name", "NAME"), "name"),
        Parameter::action("demo", "demo/flat", "FLAT").write("/api/demo", "{\"flattened\": 1}"),
    ]);
    params::refresh(None);
    std::thread::spawn(|| loop {
        params::refresh(None);
        std::thread::sleep(std::time::Duration::from_millis(200));
    });
    let port = std::env::var("WBS_AES70_PORT").unwrap_or_else(|_| "9118".into());
    let listener = std::net::TcpListener::bind(format!("127.0.0.1:{port}"))?;
    println!("AES70 demo device on 127.0.0.1:{port}");
    wbs_aes70::serve_on(listener);
    Ok(())
}
