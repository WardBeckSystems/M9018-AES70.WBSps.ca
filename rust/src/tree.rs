// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The object tree: the root block, one block for each module, one object for each parameter of the Tap's registry, and
//! the two managers a controller needs (device and subscription).
//!
//! Object numbers come from the path, so that a controller's saved numbers stay the same after a restart.

use crate::wire::{Reader, Status, Writer};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use wbs_plugin::blocks::Graph;
use wbs_plugin::params::{Kind, Parameter};

pub const DEVICE_MANAGER: u32 = 1;
pub const SUBSCRIPTION_MANAGER: u32 = 4;
pub const ROOT: u32 = 100;

/// The tree of the parameters that the Tap serves now.
#[derive(Default)]
pub struct Tree {
    /// module name → (block number, the object numbers of its parameters)
    pub modules: BTreeMap<&'static str, (u32, Vec<u32>)>,
    /// object number → parameter
    pub parameters: HashMap<u32, Parameter>,
    /// parameter path → object number
    pub numbers: HashMap<String, u32>,
    /// the blocks of the devices inside the module blocks (wbs_plugin::blocks): object number → block
    pub blocks: BTreeMap<u32, Container>,
    /// parameter object number → the block that holds it, when a device block holds it
    holders: HashMap<u32, u32>,
    /// the signal paths between devices
    root_paths: Vec<(u32, u32, bool)>,
}

/// One OcaBlock below a module block: a device, or one processing block of a device.
pub struct Container {
    pub role: String,
    pub label: String,
    pub owner: u32,
    pub members: Vec<u32>,
    /// the signal paths between the members: (source block, destination block, side chain or control)
    pub paths: Vec<(u32, u32, bool)>,
    /// "gain", "mute" …: what the block does
    pub kind: String,
}

/// A number from the path (FNV-1a, Fowler–Noll–Vo), above the numbers that AES70 keeps for itself.
fn number_of(path: &str) -> u32 {
    let hash = path.bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ byte as u32).wrapping_mul(0x0100_0193));
    hash | 0x1000_0000
}

impl Tree {
    pub fn new(parameters: impl Iterator<Item = Parameter>) -> Tree {
        let mut tree = Tree::default();
        let mut taken = std::collections::HashSet::new();
        let mut free = |path: &str| {
            let mut number = number_of(path);
            while !taken.insert(number) {
                number = number.wrapping_add(1) | 0x1000_0000;
            }
            number
        };
        let mut sorted: Vec<Parameter> = parameters.collect();
        sorted.sort_by(|first, second| first.path.cmp(&second.path));
        for parameter in sorted {
            let number = free(&parameter.path);
            let module = tree.modules.entry(parameter.module).or_insert_with(|| (free(&format!("module:{}", parameter.module)), Vec::new()));
            module.1.push(number);
            tree.numbers.insert(parameter.path.clone(), number);
            tree.parameters.insert(number, parameter);
        }
        let graph = wbs_plugin::blocks::graph(tree.parameters.values());
        tree.lay(&graph, &mut free);
        tree
    }

    /// Puts the parameters that the block model names into device and processing blocks, with the signal paths.
    /// The number of a parameter's object does not change, only its owner.
    fn lay(&mut self, graph: &Graph, free: &mut dyn FnMut(&str) -> u32) {
        let mut places = vec![(0, 0); graph.blocks.len()];
        for device in &graph.devices {
            let Some(module) = self.modules.get_mut(device.module) else { continue };
            let device_number = free(&format!("device:{}", device.name));
            let module_number = module.0;
            module.1.push(device_number);
            let mut members = Vec::new();
            for &place in &device.blocks {
                let block = &graph.blocks[place];
                let number = free(&format!("block:{}", block.name));
                members.push(number);
                places[place] = (number, device_number);
                let held: Vec<u32> = block.parameters.iter().filter_map(|path| self.numbers.get(path).copied()).collect();
                for &parameter in &held {
                    self.holders.insert(parameter, number);
                }
                self.blocks.insert(number, Container { role: block.name.clone(), label: block.label.clone(), owner: device_number, members: held, paths: Vec::new(), kind: block.role.clone() });
            }
            self.blocks.insert(device_number, Container { role: device.name.clone(), label: device.title.clone(), owner: module_number, members, paths: Vec::new(), kind: "device".into() });
        }
        for (_, members) in self.modules.values_mut() {
            members.retain(|number| !self.holders.contains_key(number));
        }
        // a path inside one device is in its block; one between devices is in the root block
        for link in &graph.links {
            let ((source, source_device), (destination, destination_device)) = (places[link.source], places[link.destination]);
            if source == 0 || destination == 0 {
                continue;
            }
            let path = (source, destination, link.control);
            match self.blocks.get_mut(&source_device).filter(|_| source_device == destination_device) {
                Some(device) => device.paths.push(path),
                None => self.root_paths.push(path),
            }
        }
    }

    /// The members of a block, and all below them: (member, the block that holds it).
    fn below(&self, target: u32, members: &[u32]) -> Vec<(u32, u32)> {
        let mut all = Vec::new();
        for &number in members {
            all.push((number, target));
            if let Some(block) = self.blocks.get(&number) {
                all.extend(self.below(number, &block.members));
            }
        }
        all
    }

    /// The ports of a block that some signal path uses: (direction, index, control).
    fn ports(&self, number: u32) -> Vec<(u8, u16, bool)> {
        let mut ports = std::collections::BTreeSet::new();
        for (source, destination, control) in self.blocks.values().flat_map(|block| &block.paths).chain(&self.root_paths) {
            let index = if *control { CONTROL_PORT } else { MAIN_PORT };
            if *source == number {
                ports.insert((OUTPUT, index, *control));
            }
            if *destination == number {
                ports.insert((INPUT, index, *control));
            }
        }
        ports.into_iter().collect()
    }

    /// The standard OCA class of a parameter when its block says what it is: a level of a gain block is an OcaGain,
    /// a mute key of a mute block is an OcaMute. Else the class of its kind.
    pub fn standard_of(&self, number: u32) -> Option<Standard> {
        let parameter = self.parameters.get(&number)?;
        let block = self.blocks.get(self.holders.get(&number)?)?;
        match &parameter.kind {
            Kind::Number { unit: "dB", .. } if block.kind == "gain" => Some(Standard::Gain),
            Kind::Bool if block.kind == "mute" && parameter.path.ends_with("mute") => Some(Standard::Mute),
            _ => None,
        }
    }

    fn class_at(&self, number: u32) -> &'static [u16] {
        match (self.standard_of(number), self.parameters.get(&number)) {
            (Some(Standard::Gain), _) => &[1, 1, 1, 5],
            (Some(Standard::Mute), _) => &[1, 1, 1, 2],
            (None, Some(parameter)) => class_of(&parameter.kind),
            (None, None) => BLOCK,
        }
    }

    /// The property that a change of this object reports.
    pub fn property_at(&self, number: u32) -> (u16, u16) {
        match (self.standard_of(number), self.parameters.get(&number)) {
            (Some(_), _) => (4, 1),
            (None, Some(parameter)) => property_of(&parameter.kind),
            (None, None) => (5, 1),
        }
    }

    /// The value of this object's parameter as AES70 writes it.
    pub fn encode_at(&self, number: u32, value: &Value) -> Writer {
        match (self.standard_of(number), self.parameters.get(&number)) {
            // OcaMuteState: 1 muted, 2 unmuted
            (Some(Standard::Mute), _) => Writer::default().byte(if value.as_bool().unwrap_or(false) { 1 } else { 2 }),
            (_, Some(parameter)) => encode(&parameter.kind, value),
            (_, None) => Writer::default(),
        }
    }

    fn block(&self, number: u32) -> Option<(&'static str, &[u32])> {
        self.modules.iter().find(|(_, block)| block.0 == number).map(|(name, block)| (*name, block.1.as_slice()))
    }
}

/// The standard OCA actuator that a parameter is served as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Standard {
    Gain,
    Mute,
}

/// The class of a parameter's object by its kind.
pub fn class_of(kind: &Kind) -> &'static [u16] {
    match kind {
        Kind::Bool | Kind::Action => &[1, 1, 1, 1, 1],
        Kind::Number { .. } => &[1, 1, 1, 1, 10],
        Kind::Text => &[1, 1, 1, 1, 12],
        Kind::Enum(_) => &[1, 1, 1, 4],
    }
}

const BLOCK: &[u16] = &[1, 1, 3];
/// OcaIODirection
const INPUT: u8 = 1;
const OUTPUT: u8 = 2;
/// Each block has at most one audio or data port and one control port in each direction.
const MAIN_PORT: u16 = 1;
const CONTROL_PORT: u16 = 2;

/// One OcaPort: the owner, its identifier (direction and index) and its role.
fn port(writer: Writer, owner: u32, direction: u8, index: u16, control: bool) -> Writer {
    writer.long(owner).byte(direction).short(index).string(match (direction, control) {
        (INPUT, false) => "in",
        (INPUT, true) => "control in",
        (_, false) => "out",
        (_, true) => "control out",
    })
}

/// The map of OcaSignalPath: an index, the source port, the destination port.
fn signal_paths(tree: &Tree, paths: &[(u32, u32, bool)]) -> Writer {
    let start = Writer::default().short(paths.len() as u16);
    paths.iter().enumerate().fold(start, |writer, (place, (source, destination, control))| {
        debug_assert!(tree.blocks.contains_key(source) && tree.blocks.contains_key(destination));
        let index = if *control { CONTROL_PORT } else { MAIN_PORT };
        let writer = port(writer.short(place as u16 + 1), *source, OUTPUT, index, *control);
        port(writer, *destination, INPUT, index, *control)
    })
}

/// One object in a member list: its number and its class identification.
fn member(writer: Writer, number: u32, class: &[u16]) -> Writer {
    class.iter().fold(writer.long(number).short(class.len() as u16), |writer, part| writer.short(*part)).short(2)
}

/// The value of a parameter as AES70 writes it.
pub fn encode(kind: &Kind, value: &Value) -> Writer {
    let writer = Writer::default();
    match kind {
        Kind::Bool => writer.byte(value.as_bool().unwrap_or(false) as u8),
        Kind::Action => writer.byte(0),
        Kind::Number { .. } => writer.float(value.as_f64().unwrap_or(0.0) as f32),
        Kind::Text => writer.string(value.as_str().unwrap_or("")),
        Kind::Enum(options) => writer.short(options.iter().position(|option| Some(option.as_str()) == value.as_str()).unwrap_or(0) as u16),
    }
}

/// The property that a change of this kind of parameter reports: the switch position, or the actuator setting.
pub fn property_of(kind: &Kind) -> (u16, u16) {
    match kind {
        Kind::Enum(_) => (4, 1),
        _ => (5, 1),
    }
}

/// The value that a Set command carries, as the registry takes it.
pub fn decode(kind: &Kind, parameters: &[u8]) -> Result<Value, Status> {
    let mut reader = Reader(parameters);
    let value = match kind {
        Kind::Bool | Kind::Action => json!(reader.byte().ok_or(Status::ParameterError)? != 0),
        Kind::Number { min, max, .. } => {
            let number = reader.float().ok_or(Status::ParameterError)? as f64;
            // the wire carries 32 bits: a hair outside a limit is the limit
            if !(number >= min - 0.001 && number <= max + 0.001) {
                return Err(Status::ParameterOutOfRange);
            }
            json!(((number * 10_000.0).round() / 10_000.0).clamp(*min, *max))
        }
        Kind::Text => json!(reader.string().ok_or(Status::ParameterError)?),
        Kind::Enum(options) => json!(options.get(reader.short().ok_or(Status::ParameterError)? as usize).ok_or(Status::ParameterOutOfRange)?),
    };
    Ok(value)
}

/// What a command asks of the tree. `read` gives a parameter's value now, `write` sets it.
pub fn call(
    tree: &Tree,
    target: u32,
    method: (u16, u16),
    parameters: &[u8],
    device_name: &str,
    read: &dyn Fn(&str) -> Value,
    write: &dyn Fn(&Parameter, Value) -> Result<(), Status>,
) -> Result<(u8, Vec<u8>), Status> {
    let answer = |count: u8, writer: Writer| Ok((count, writer.0));
    let empty = Writer::default;
    if target == DEVICE_MANAGER {
        return match method {
            (1, 1) => answer(1, [1, 3, 1].iter().fold(empty().short(3), |writer, part| writer.short(*part)).short(2)),
            (3, 1) => answer(1, empty().short(3)),
            (3, 3) => answer(1, empty().string(device_name)),
            (3, 4) => answer(1, empty().string(device_name)),
            (3, 6) => answer(1, empty().string("Ward-Beck Systems").string("Ward-Beck Audio Tap").string(env!("CARGO_PKG_VERSION"))),
            (3, 11) => answer(1, empty().byte(1)),
            _ => Err(Status::NotImplemented),
        };
    }
    let parameter = tree.parameters.get(&target);
    let block = tree.block(target);
    let container = tree.blocks.get(&target);
    let (class, role, label, owner): (&[u16], String, String, u32) = if target == ROOT {
        (BLOCK, "Root".into(), device_name.into(), 0)
    } else if let Some((name, _)) = block {
        (BLOCK, name.into(), name.to_uppercase(), ROOT)
    } else if let Some(container) = container {
        (BLOCK, container.role.clone(), container.label.clone(), container.owner)
    } else if let Some(parameter) = parameter {
        let owner = tree.holders.get(&target).copied().unwrap_or_else(|| tree.modules[parameter.module].0);
        (tree.class_at(target), parameter.path.clone(), parameter.label.clone(), owner)
    } else {
        return Err(Status::BadObjectNumber);
    };
    match method {
        (1, 1) => return answer(1, class.iter().fold(empty().short(class.len() as u16), |writer, part| writer.short(*part)).short(2)),
        (1, 2) => return answer(1, empty().byte(0)),
        (1, 5) => return answer(1, empty().string(&role)),
        (2, 1) => return answer(1, empty().byte(1)),
        (2, 8) => return answer(1, empty().string(&label)),
        (2, 10) => return answer(1, empty().long(owner)),
        _ => {}
    }
    // OcaWorker GetPorts: the ports of a processing block, as its signal paths name them
    if method == (2, 5) {
        let ports = tree.ports(target);
        return answer(1, ports.iter().fold(empty().short(ports.len() as u16), |writer, (direction, index, control)| port(writer, target, *direction, *index, *control)));
    }
    let Some(parameter) = parameter else {
        let held: Vec<u32> = match (block, container) {
            (Some((_, members)), _) => members.to_vec(),
            (None, Some(container)) => container.members.clone(),
            (None, None) => tree.modules.values().map(|block| block.0).collect(),
        };
        // the module blocks under the root also list their members
        let all = || {
            let mut all = tree.below(target, &held);
            if target == ROOT {
                for (number, members) in tree.modules.values() {
                    all.extend(tree.below(*number, members));
                }
            }
            all
        };
        return match method {
            (3, 5) => answer(1, held.iter().fold(empty().short(held.len() as u16), |writer, number| member(writer, *number, tree.class_at(*number)))),
            (3, 6) => {
                let all = all();
                answer(1, all.iter().fold(empty().short(all.len() as u16), |writer, (number, holder)| member(writer, *number, tree.class_at(*number)).long(*holder)))
            }
            // OcaBlock GetSignalPaths, and GetSignalPathsRecursive
            (3, 9 | 10) => {
                let mut paths: Vec<(u32, u32, bool)> = container.map_or_else(Vec::new, |container| container.paths.clone());
                if target == ROOT {
                    paths.extend(&tree.root_paths);
                }
                if method.1 == 10 {
                    paths.extend(all().iter().filter_map(|(number, _)| tree.blocks.get(number)).flat_map(|block| block.paths.iter().copied()));
                }
                Ok((1, signal_paths(tree, &paths).0))
            }
            _ => Err(Status::NotImplemented),
        };
    };
    let value = || read(&parameter.path);
    // OcaGain GetGain 4.1 and SetGain 4.2; OcaMute GetState 4.1 and SetState 4.2
    if let Some(standard) = tree.standard_of(target) {
        return match (standard, &parameter.kind, method) {
            (Standard::Gain, Kind::Number { min, max, .. }, (4, 1)) => answer(3, encode(&parameter.kind, &value()).float(*min as f32).float(*max as f32)),
            (Standard::Gain, _, (4, 2)) => {
                write(parameter, decode(&parameter.kind, parameters)?)?;
                answer(0, empty())
            }
            (Standard::Mute, _, (4, 1)) => answer(1, tree.encode_at(target, &value())),
            (Standard::Mute, _, (4, 2)) => {
                let state = Reader(parameters).byte().ok_or(Status::ParameterError)?;
                if !(1..=2).contains(&state) {
                    return Err(Status::ParameterOutOfRange);
                }
                write(parameter, json!(state == 1))?;
                answer(0, empty())
            }
            _ => Err(Status::NotImplemented),
        };
    }
    match (&parameter.kind, method) {
        (Kind::Bool | Kind::Action | Kind::Text, (5, 1)) => answer(1, encode(&parameter.kind, &value())),
        (Kind::Number { min, max, .. }, (5, 1)) => answer(3, encode(&parameter.kind, &value()).float(*min as f32).float(*max as f32)),
        (Kind::Text, (5, 3)) => answer(1, empty().short(u16::MAX)),
        (Kind::Enum(options), (4, 1)) => answer(3, encode(&parameter.kind, &value()).short(0).short(options.len().saturating_sub(1) as u16)),
        (Kind::Enum(options), (4, 3)) => {
            let position = Reader(parameters).short().ok_or(Status::ParameterError)?;
            answer(1, empty().string(options.get(position as usize).ok_or(Status::ParameterOutOfRange)?))
        }
        (Kind::Enum(options), (4, 5)) => answer(1, options.iter().fold(empty().short(options.len() as u16), |writer, option| writer.string(option))),
        (Kind::Enum(_), (4, 2)) | (Kind::Bool | Kind::Action | Kind::Number { .. } | Kind::Text, (5, 2)) => {
            let wanted = decode(&parameter.kind, parameters)?;
            // an action starts on "true"; "false" is its rest position
            if parameter.kind != Kind::Action || wanted == json!(true) {
                write(parameter, wanted)?;
            }
            answer(0, empty())
        }
        _ => Err(Status::NotImplemented),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Tree {
        Tree::new(
            [
                Parameter::number("faders", "faders/1/level", "FADERS 1 · LEVEL", -60.0, 10.0, "dB", 0.1),
                Parameter::boolean("faders", "faders/1/on", "FADERS 1 · ON"),
                Parameter::options("equaliser", "equaliser/shape", "SHAPE", &["BELL", "SHELF"]),
                Parameter::text("equaliser", "equaliser/name", "NAME"),
                Parameter::action("equaliser", "equaliser/flat", "FLAT"),
            ]
            .into_iter(),
        )
    }

    #[test]
    fn every_parameter_reads_and_writes() {
        let tree = sample();
        assert_eq!(tree.parameters.len(), 5);
        for (number, parameter) in &tree.parameters {
            let (get, set) = if matches!(parameter.kind, Kind::Enum(_)) { ((4, 1), (4, 2)) } else { ((5, 1), (5, 2)) };
            let sent = std::cell::RefCell::new(None);
            let write = |_: &Parameter, value: Value| {
                *sent.borrow_mut() = Some(value);
                Ok(())
            };
            let value = match parameter.kind {
                Kind::Number { .. } => json!(-6.5),
                Kind::Enum(_) => json!("SHELF"),
                Kind::Text => json!("VOICE"),
                _ => json!(true),
            };
            assert!(call(&tree, *number, get, &[], "tap", &|_| value.clone(), &write).is_ok(), "{}", parameter.path);
            let encoded = if parameter.kind == Kind::Action { Writer::default().byte(1) } else { encode(&parameter.kind, &value) };
            assert!(call(&tree, *number, set, &encoded.0, "tap", &|_| Value::Null, &write).is_ok(), "{}", parameter.path);
            assert_eq!(sent.borrow().as_ref(), Some(&value), "{}", parameter.path);
        }
    }

    #[test]
    fn blocks_hold_their_parameters_and_say_the_signal_paths() {
        wbs_plugin::blocks::declare(
            r#"{"format": 1, "devices": [{"device": "T1", "title": "Test", "blocks": [
                {"id": "gain", "label": "GAIN", "role": "gain", "parameters": ["blocktest/level"]},
                {"id": "mute", "label": "MUTE", "role": "mute", "parameters": ["blocktest/mute"]}],
              "connections": [["gain", "mute"]]}]}"#,
        );
        let tree = Tree::new(
            [
                Parameter::number("blocktest", "blocktest/level", "LEVEL", -60.0, 10.0, "dB", 0.1),
                Parameter::boolean("blocktest", "blocktest/mute", "MUTE"),
            ]
            .into_iter(),
        );
        let (level, mute) = (tree.numbers["blocktest/level"], tree.numbers["blocktest/mute"]);
        assert_eq!((level, mute), (number_of("blocktest/level"), number_of("blocktest/mute")));
        assert_eq!((tree.standard_of(level), tree.standard_of(mute)), (Some(Standard::Gain), Some(Standard::Mute)));
        let write = |_: &Parameter, _: Value| Ok(());
        let ask = |target, method| call(&tree, target, method, &[], "tap", &|_| json!(true), &write);
        let module = tree.modules["blocktest"].clone();
        assert_eq!(module.1.len(), 1, "the module block holds the device block only");
        // one signal path: count 1, then index 1
        let (_, paths) = ask(module.1[0], (3, 9)).unwrap();
        assert_eq!(&paths[..4], &[0, 1, 0, 1]);
        assert_eq!(ask(mute, (4, 1)).unwrap().1, [1]);
        let (count, ports) = ask(tree.holders[&level], (2, 5)).unwrap();
        assert_eq!((count, &ports[..2]), (1, &[0u8, 1][..]));
    }

    #[test]
    fn numbers_stay_and_limits_hold() {
        assert_eq!(sample().numbers, sample().numbers);
        let kind = Kind::Number { min: -60.0, max: 10.0, unit: "dB", step: 0.1 };
        assert_eq!(decode(&kind, &Writer::default().float(11.0).0), Err(Status::ParameterOutOfRange));
        assert_eq!(decode(&kind, &Writer::default().float(f32::NAN).0), Err(Status::ParameterOutOfRange));
    }
}
