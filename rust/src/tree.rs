// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The object tree: the root block, one block for each module, one object for each parameter of the Tap's registry, and
//! the two managers a controller needs (device and subscription).
//!
//! Object numbers come from the path, so that a controller's saved numbers stay the same after a restart.

use crate::wire::{Reader, Status, Writer};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use wbs_plugin::params::{Kind, Param};

pub const DEVICE_MANAGER: u32 = 1;
pub const SUBSCRIPTION_MANAGER: u32 = 4;
pub const ROOT: u32 = 100;

/// The tree of the parameters that the Tap serves now.
#[derive(Default)]
pub struct Tree {
    /// module name → (block number, the object numbers of its parameters)
    pub modules: BTreeMap<&'static str, (u32, Vec<u32>)>,
    /// object number → parameter
    pub parameters: HashMap<u32, Param>,
    /// parameter path → object number
    pub numbers: HashMap<String, u32>,
}

/// A number from the path (FNV-1a, Fowler–Noll–Vo), above the numbers that AES70 keeps for itself.
fn number_of(path: &str) -> u32 {
    let hash = path.bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ byte as u32).wrapping_mul(0x0100_0193));
    hash | 0x1000_0000
}

impl Tree {
    pub fn new(parameters: impl Iterator<Item = Param>) -> Tree {
        let mut tree = Tree::default();
        let mut taken = std::collections::HashSet::new();
        let mut free = |path: &str| {
            let mut number = number_of(path);
            while !taken.insert(number) {
                number = number.wrapping_add(1) | 0x1000_0000;
            }
            number
        };
        let mut sorted: Vec<Param> = parameters.collect();
        sorted.sort_by(|first, second| first.path.cmp(&second.path));
        for parameter in sorted {
            let number = free(&parameter.path);
            let module = tree.modules.entry(parameter.module).or_insert_with(|| (free(&format!("module:{}", parameter.module)), Vec::new()));
            module.1.push(number);
            tree.numbers.insert(parameter.path.clone(), number);
            tree.parameters.insert(number, parameter);
        }
        tree
    }

    fn block(&self, number: u32) -> Option<(&'static str, &[u32])> {
        self.modules.iter().find(|(_, block)| block.0 == number).map(|(name, block)| (*name, block.1.as_slice()))
    }
}

/// The class of a parameter's object.
pub fn class_of(kind: &Kind) -> &'static [u16] {
    match kind {
        Kind::Bool | Kind::Action => &[1, 1, 1, 1, 1],
        Kind::Number { .. } => &[1, 1, 1, 1, 10],
        Kind::Text => &[1, 1, 1, 1, 12],
        Kind::Enum(_) => &[1, 1, 1, 4],
    }
}

const BLOCK: &[u16] = &[1, 1, 3];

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
    write: &dyn Fn(&Param, Value) -> Result<(), Status>,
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
    let (class, role, label, owner): (&[u16], String, String, u32) = if target == ROOT {
        (BLOCK, "Root".into(), device_name.into(), 0)
    } else if let Some((name, _)) = block {
        (BLOCK, name.into(), name.to_uppercase(), ROOT)
    } else if let Some(parameter) = parameter {
        (class_of(&parameter.kind), parameter.path.clone(), parameter.label.clone(), tree.modules[parameter.module].0)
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
    let Some(parameter) = parameter else {
        let blocks = || tree.modules.values().map(|block| block.0);
        let held: Vec<u32> = match block {
            Some((_, members)) => members.to_vec(),
            None => blocks().collect(),
        };
        let class_at = |number: &u32| tree.parameters.get(number).map_or(BLOCK, |parameter| class_of(&parameter.kind));
        return match method {
            (3, 5) => answer(1, held.iter().fold(empty().short(held.len() as u16), |writer, number| member(writer, *number, class_at(number)))),
            (3, 6) => {
                let mut all: Vec<(u32, u32)> = held.iter().map(|number| (*number, target)).collect();
                if target == ROOT {
                    all.extend(tree.modules.values().flat_map(|block| block.1.iter().map(|number| (*number, block.0))));
                }
                answer(1, all.iter().fold(empty().short(all.len() as u16), |writer, (number, container)| member(writer, *number, class_at(number)).long(*container)))
            }
            _ => Err(Status::NotImplemented),
        };
    };
    let value = || read(&parameter.path);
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
                Param::number("faders", "faders/1/level", "FADERS 1 · LEVEL", -60.0, 10.0, "dB", 0.1),
                Param::boolean("faders", "faders/1/on", "FADERS 1 · ON"),
                Param::options("equaliser", "equaliser/shape", "SHAPE", &["BELL", "SHELF"]),
                Param::text("equaliser", "equaliser/name", "NAME"),
                Param::action("equaliser", "equaliser/flat", "FLAT"),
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
            let write = |_: &Param, value: Value| {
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
    fn numbers_stay_and_limits_hold() {
        assert_eq!(sample().numbers, sample().numbers);
        let kind = Kind::Number { min: -60.0, max: 10.0, unit: "dB", step: 0.1 };
        assert_eq!(decode(&kind, &Writer::default().float(11.0).0), Err(Status::ParameterOutOfRange));
        assert_eq!(decode(&kind, &Writer::default().float(f32::NAN).0), Err(Status::ParameterOutOfRange));
    }
}
