// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The TCP (Transmission Control Protocol) server: one thread reads each controller (the receiver), one thread tells
//! each change to the subscribers (the transmitter).

use crate::tree::{self, Tree};
use crate::wire::{self, kind, Reader, Status, Writer};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wbs_common::limit::{ConnectionLimit, IDLE_TIMEOUT, MAXIMUM_CONNECTIONS};
use wbs_plugin::params;

/// How often the changes go out, and how often a quiet connection is looked at.
const TICK: Duration = Duration::from_millis(100);

/// How a subscriber asked to be told.
#[derive(Clone)]
enum Subscription {
    /// The first event model: the controller's object and method, and its context bytes.
    First((u32, u16, u16), Vec<u8>),
    Second,
}

/// One controller.
struct Client {
    /// The controller's address. Why: `WBS_CONTROL_PEERS` decides by it who can write. AES70 (OCP.1, Open Control
    /// Protocol 1) carries no token here.
    peer: Option<IpAddr>,
    stream: Mutex<TcpStream>,
    subscriptions: Mutex<HashMap<u32, Subscription>>,
}

impl Client {
    fn send(&self, bytes: &[u8]) {
        let mut stream = crate::lock(&self.stream);
        if stream.write_all(bytes).is_err() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

fn clients() -> &'static Mutex<HashMap<u64, Arc<Client>>> {
    static CLIENTS: OnceLock<Mutex<HashMap<u64, Arc<Client>>>> = OnceLock::new();
    CLIENTS.get_or_init(Default::default)
}

/// The number of controllers connected.
pub fn connected() -> usize {
    crate::lock(clients()).len()
}

/// The tree, made again when the number of parameters changes.
pub fn current_tree() -> Arc<Tree> {
    static CACHE: Mutex<Option<(usize, Instant, Arc<Tree>)>> = Mutex::new(None);
    let mut cache = crate::lock(&CACHE);
    if let Some((count, made, tree)) = cache.as_ref() {
        if made.elapsed() < Duration::from_secs(1) || *count == params::count() {
            return tree.clone();
        }
    }
    let tree = Arc::new(Tree::new(params::served().into_iter().map(|entry| entry.param)));
    *cache = Some((params::count(), Instant::now(), tree.clone()));
    tree
}

/// The longest silence of a controller before its connection is closed: three of the keepalive intervals that it asked
/// for, and at most IDLE_TIMEOUT (also for a controller that asked for none). Why: a silent connection, or one with a
/// huge interval, must not hold its place for ever.
fn longest_silence(keepalive: Option<Duration>) -> Duration {
    keepalive.map_or(IDLE_TIMEOUT, |interval| interval.saturating_mul(3).min(IDLE_TIMEOUT))
}

/// Serves each controller on its own thread (at most MAXIMUM_CONNECTIONS), and tells the changes.
pub fn serve(listener: TcpListener) {
    std::thread::Builder::new().name("aes70-transmit".into()).spawn(transmit).ok();
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let limit = ConnectionLimit::new("AES70", MAXIMUM_CONNECTIONS);
    for stream in listener.incoming().flatten() {
        limit.spawn("aes70-receive", move || {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let peer = stream.peer_addr().ok().map(|address| address.ip());
            receive(number, stream, peer);
            crate::lock(clients()).remove(&number);
        });
    }
}

fn receive(number: u64, mut stream: TcpStream, peer: Option<IpAddr>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(TICK));
    let Ok(writer) = stream.try_clone() else { return };
    let _ = writer.set_write_timeout(Some(Duration::from_secs(2)));
    let client = Arc::new(Client { peer, stream: Mutex::new(writer), subscriptions: Default::default() });
    crate::lock(clients()).insert(number, client.clone());
    let mut received = Vec::new();
    let mut buffer = [0u8; 4096];
    let (mut heard, mut told) = (Instant::now(), Instant::now());
    // the interval the controller asked for, and its bytes to send back
    let mut keepalive: Option<(Duration, Vec<u8>)> = None;
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => return,
            Ok(count) => {
                received.extend(&buffer[..count]);
                heard = Instant::now();
            }
            Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        loop {
            match wire::take(&mut received) {
                Ok(None) => break,
                Ok(Some((kind::KEEPALIVE, _, records))) => {
                    let mut reader = Reader(&records);
                    let interval = if records.len() == 4 {
                        reader.long().map(|milliseconds| Duration::from_millis(milliseconds as u64))
                    } else {
                        reader.short().map(|seconds| Duration::from_secs(seconds as u64))
                    };
                    let Some(interval) = interval.filter(|interval| !interval.is_zero()) else { return };
                    keepalive = Some((interval, records));
                    client.send(&wire::keepalive(&keepalive.as_ref().unwrap().1));
                    told = Instant::now();
                }
                Ok(Some((found @ (kind::COMMAND | kind::COMMAND_RESPONSE_REQUIRED), count, records))) => {
                    let Some(commands) = wire::commands(count, &records) else { return };
                    for command in commands {
                        let outcome = run(&client, &command);
                        if found == kind::COMMAND_RESPONSE_REQUIRED {
                            let (status, parameter_count, data) = match outcome {
                                Ok((parameter_count, data)) => (Status::Ok, parameter_count, data),
                                Err(status) => (status, 0, Vec::new()),
                            };
                            client.send(&wire::response(command.handle, status, parameter_count, &data));
                            told = Instant::now();
                        }
                    }
                }
                Ok(Some(_)) => {}
                Err(_) => return,
            }
        }
        if heard.elapsed() > longest_silence(keepalive.as_ref().map(|(interval, _)| *interval)) {
            return;
        }
        if let Some((interval, bytes)) = &keepalive {
            if told.elapsed() >= *interval {
                client.send(&wire::keepalive(bytes));
                told = Instant::now();
            }
        }
    }
}

fn run(client: &Client, command: &wire::Command) -> Result<(u8, Vec<u8>), Status> {
    let method = (command.level, command.index);
    if command.target == tree::SUBSCRIPTION_MANAGER {
        return subscription(client, method, &command.parameters);
    }
    params::want();
    let read = |path: &str| params::find_served(path).map_or(serde_json::Value::Null, |entry| entry.value);
    let write = |parameter: &params::Parameter, value: serde_json::Value| {
        if !wbs_common::guard::control_write_allowed(client.peer, None) || !crate::control() {
            return Err(Status::PermissionDenied);
        }
        params::set(&parameter.path, &value).map(|_| ()).map_err(|error| {
            wbs_log::warn("AES70", &format!("set {}: {error}", parameter.path));
            Status::ProcessingFailed
        })
    };
    tree::call(&current_tree(), command.target, method, &command.parameters, &wbs_sdp::host_name(), &read, &write)
}

/// The most objects that one controller subscribes to, and the longest context of a subscription in bytes.
///
/// Why: any machine on the network can subscribe, to any number of objects, and each context can have 65535 bytes. It is
/// memory for as long as the controller stays connected.
const MOST_SUBSCRIPTIONS: usize = 16_384;
const LONGEST_CONTEXT: usize = 1_024;

/// The subscription manager: AddSubscription (3,1), RemoveSubscription (3,2), and the second event model's
/// AddSubscription (3,8) and RemoveSubscription (3,9). The event is always PropertyChanged of one object.
fn subscription(client: &Client, method: (u16, u16), parameters: &[u8]) -> Result<(u8, Vec<u8>), Status> {
    if method == (1, 1) {
        return Ok((1, Writer::default().short(3).short(1).short(3).short(4).short(2).0));
    }
    let mut reader = Reader(parameters);
    let emitter = reader.long().ok_or(Status::ParameterError)?;
    let (_level, _index) = (reader.short(), reader.short());
    if matches!(method, (3, 1) | (3, 8)) {
        let subscriptions = crate::lock(&client.subscriptions);
        if subscriptions.len() >= MOST_SUBSCRIPTIONS && !subscriptions.contains_key(&emitter) {
            return Err(Status::ProcessingFailed);
        }
    }
    match method {
        (3, 1) => {
            let subscriber = (|| Some((reader.long()?, reader.short()?, reader.short()?)))().ok_or(Status::ParameterError)?;
            let length = reader.short().filter(|length| *length as usize <= LONGEST_CONTEXT).ok_or(Status::ParameterError)?;
            let context = reader.take(length as usize).ok_or(Status::ParameterError)?.to_vec();
            crate::lock(&client.subscriptions).insert(emitter, Subscription::First(subscriber, context));
        }
        (3, 8) => {
            crate::lock(&client.subscriptions).insert(emitter, Subscription::Second);
        }
        (3, 2) | (3, 9) => {
            crate::lock(&client.subscriptions).remove(&emitter);
        }
        _ => return Err(Status::NotImplemented),
    }
    Ok((0, Vec::new()))
}

fn transmit() {
    let mut revision = 0;
    loop {
        std::thread::sleep(TICK);
        let listening: Vec<Arc<Client>> = crate::lock(clients()).values().filter(|client| !crate::lock(&client.subscriptions).is_empty()).cloned().collect();
        if listening.is_empty() {
            continue;
        }
        params::want();
        let (now, changed) = params::since_served(revision);
        revision = now;
        if changed.is_empty() {
            continue;
        }
        let tree = current_tree();
        for entry in &changed {
            let Some(number) = tree.numbers.get(&entry.param.path) else { continue };
            let property = tree.property_at(*number);
            let mut data = Writer::default().short(property.0).short(property.1).0;
            data.extend(tree.encode_at(*number, &entry.value).0);
            // the change type: the current value changed
            data.push(1);
            for client in &listening {
                let Some(subscription) = crate::lock(&client.subscriptions).get(number).cloned() else { continue };
                match subscription {
                    Subscription::First(subscriber, context) => client.send(&wire::notification_first(subscriber, &context, *number, &data)),
                    Subscription::Second => client.send(&wire::notification_second(*number, &data)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wbs_plugin::params::Parameter;

    /// One controller cannot fill the memory with subscriptions.
    #[test]
    fn the_subscriptions_of_a_controller_have_a_limit() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = Client { peer: None, stream: Mutex::new(TcpStream::connect(listener.local_addr().unwrap()).unwrap()), subscriptions: Default::default() };
        let add = |emitter: u32, context: usize| {
            let mut parameters = Writer::default().long(emitter).short(1).short(1).long(9).short(1).short(1).short(context as u16).0;
            parameters.extend(vec![0; context]);
            subscription(&client, (3, 1), &parameters)
        };
        assert!(add(1, LONGEST_CONTEXT).is_ok());
        assert!(matches!(add(2, LONGEST_CONTEXT + 1), Err(Status::ParameterError)));
        for emitter in 2..=MOST_SUBSCRIPTIONS as u32 {
            assert!(add(emitter, 0).is_ok());
        }
        assert!(matches!(add(70_000, 0), Err(Status::ProcessingFailed)));
        assert!(add(5, 0).is_ok(), "a known one again");
    }

    /// With WBS_CONTROL_PEERS set, a Set from an address that is not listed is answered PermissionDenied, although
    /// CONTROL is on; a Get still answers.
    #[test]
    fn an_unlisted_address_reads_and_does_not_write() {
        params::declare(vec![Parameter::boolean("aes70test", "aes70test/on", "AES70TEST · ON").write("/api/aes70test", r#"{"on": $v}"#)]);
        wbs_common::guard::set_control_peers(Some("192.0.2.10"));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = |peer: &str| Client {
            peer: Some(peer.parse().unwrap()),
            stream: Mutex::new(TcpStream::connect(listener.local_addr().unwrap()).unwrap()),
            subscriptions: Default::default(),
        };
        let number = *current_tree().numbers.get("aes70test/on").expect("the parameter is an object");
        // OcaBoolean: GetSetting (5,1) and SetSetting (5,2)
        let command = |index: u16, parameters: Vec<u8>| wire::Command { handle: 1, target: number, level: 5, index, parameters };
        let set = command(2, vec![1]);
        assert!(matches!(run(&client("192.0.2.99"), &set), Err(Status::PermissionDenied)));
        for allowed in ["192.0.2.10", "127.0.0.1"] {
            assert!(!matches!(run(&client(allowed), &set), Err(Status::PermissionDenied)), "{allowed}");
        }
        assert!(run(&client("192.0.2.99"), &command(1, Vec::new())).is_ok());
        wbs_common::guard::set_control_peers(None);
    }

    #[test]
    fn a_silent_controller_is_not_kept_for_ever() {
        assert_eq!(longest_silence(None), IDLE_TIMEOUT);
        assert_eq!(longest_silence(Some(Duration::from_secs(2))), Duration::from_secs(6));
        assert_eq!(longest_silence(Some(Duration::from_secs(u64::MAX))), IDLE_TIMEOUT);
    }

    #[test]
    fn a_flood_gets_no_more_than_the_maximum() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || serve(listener));
        // each is closed by the server or held: one over the maximum is closed
        let held: Vec<TcpStream> = (0..MAXIMUM_CONNECTIONS).map(|_| TcpStream::connect(address).unwrap()).collect();
        let mut over = TcpStream::connect(address).unwrap();
        over.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert!(matches!(over.read(&mut [0u8; 1]), Ok(0)), "the connection over the maximum stayed open");
        let mut first = &held[0];
        first.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        assert!(first.read(&mut [0u8; 1]).is_err(), "a connection within the maximum was closed");
    }
}
