// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! OCP.1 (Open Control Protocol 1), the binary form of AES70: the message header, commands, responses, notifications
//! and keep-alives. All numbers are big-endian.

/// The first byte of each message.
pub const SYNC: u8 = 0x3b;
/// The protocol version in each message header.
const VERSION: u16 = 1;
/// The largest message that the device reads.
const LARGEST: usize = 1 << 20;

/// The kinds of message.
pub mod kind {
    /// A command that wants no response.
    pub const COMMAND: u8 = 0;
    /// A command that wants a response.
    pub const COMMAND_RESPONSE_REQUIRED: u8 = 1;
    /// A notification of the first event model.
    pub const NOTIFICATION: u8 = 2;
    /// A response.
    pub const RESPONSE: u8 = 3;
    /// A keep-alive.
    pub const KEEPALIVE: u8 = 4;
    /// A notification of the second event model.
    pub const NOTIFICATION_SECOND: u8 = 5;
}

/// The status byte of a response.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Ok = 0,
    BadObjectNumber = 5,
    ParameterError = 6,
    ParameterOutOfRange = 7,
    NotImplemented = 8,
    ProcessingFailed = 10,
    PermissionDenied = 15,
}

/// One command of a controller.
#[derive(Debug, PartialEq)]
pub struct Command {
    pub handle: u32,
    pub target: u32,
    pub level: u16,
    pub index: u16,
    pub parameters: Vec<u8>,
}

/// Writes the values of a parameter block or of event data.
#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn byte(mut self, value: u8) -> Self {
        self.0.push(value);
        self
    }
    pub fn short(mut self, value: u16) -> Self {
        self.0.extend(value.to_be_bytes());
        self
    }
    pub fn long(mut self, value: u32) -> Self {
        self.0.extend(value.to_be_bytes());
        self
    }
    pub fn float(self, value: f32) -> Self {
        self.long(value.to_bits())
    }
    /// A string: the number of code points, then the UTF-8 (Unicode Transformation Format, 8 bit) bytes.
    pub fn string(mut self, value: &str) -> Self {
        let text: String = value.chars().take(u16::MAX as usize).collect();
        self = self.short(text.chars().count() as u16);
        self.0.extend(text.as_bytes());
        self
    }
}

/// Reads the values of a parameter block.
pub struct Reader<'bytes>(pub &'bytes [u8]);

impl<'bytes> Reader<'bytes> {
    pub fn take(&mut self, count: usize) -> Option<&'bytes [u8]> {
        let (head, tail) = (self.0.get(..count)?, self.0.get(count..)?);
        self.0 = tail;
        Some(head)
    }
    pub fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }
    pub fn short(&mut self) -> Option<u16> {
        self.take(2).map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
    }
    pub fn long(&mut self) -> Option<u32> {
        self.take(4).map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
    pub fn float(&mut self) -> Option<f32> {
        self.long().map(f32::from_bits)
    }
    pub fn string(&mut self) -> Option<String> {
        let points = self.short()?;
        let mut bytes = Vec::new();
        for _ in 0..points {
            let first = self.byte()?;
            let following = match first {
                0x00..=0x7f => 0,
                0xc0..=0xdf => 1,
                0xe0..=0xef => 2,
                _ => 3,
            };
            bytes.push(first);
            bytes.extend(self.take(following)?);
        }
        String::from_utf8(bytes).ok()
    }
}

/// Frames `count` records of one kind as one message.
pub fn message(kind: u8, count: u16, records: &[u8]) -> Vec<u8> {
    let mut out = Writer::default().byte(SYNC).short(VERSION).long(records.len() as u32 + 9).byte(kind).short(count).0;
    out.extend(records);
    out
}

/// Takes the first whole message of `received`: (kind, count, records). None while it is not all there.
/// An error: the bytes are not OCP.1, and the connection closes.
pub fn take(received: &mut Vec<u8>) -> Result<Option<(u8, u16, Vec<u8>)>, &'static str> {
    if received.first().is_some_and(|first| *first != SYNC) {
        return Err("not OCP.1");
    }
    if received.len() < 10 {
        return Ok(None);
    }
    let size = u32::from_be_bytes([received[3], received[4], received[5], received[6]]) as usize;
    if !(9..=LARGEST).contains(&size) {
        return Err("bad message size");
    }
    // the sync byte is not counted in the size
    if received.len() < size + 1 {
        return Ok(None);
    }
    let kind = received[7];
    let count = u16::from_be_bytes([received[8], received[9]]);
    let records = received[10..size + 1].to_vec();
    received.drain(..size + 1);
    Ok(Some((kind, count, records)))
}

/// Reads the commands of one message.
pub fn commands(count: u16, records: &[u8]) -> Option<Vec<Command>> {
    let mut reader = Reader(records);
    (0..count)
        .map(|_| {
            let size = reader.long()? as usize;
            let mut record = Reader(reader.take(size.checked_sub(4)?)?);
            let (handle, target, level, index) = (record.long()?, record.long()?, record.short()?, record.short()?);
            record.byte()?;
            Some(Command { handle, target, level, index, parameters: record.0.to_vec() })
        })
        .collect()
}

/// One response message.
pub fn response(handle: u32, status: Status, parameter_count: u8, data: &[u8]) -> Vec<u8> {
    let mut record = Writer::default().long(data.len() as u32 + 10).long(handle).byte(status as u8).byte(parameter_count).0;
    record.extend(data);
    message(kind::RESPONSE, 1, &record)
}

/// A keep-alive with the interval as the controller said it (2 bytes: seconds; 4 bytes: milliseconds).
pub fn keepalive(interval: &[u8]) -> Vec<u8> {
    message(kind::KEEPALIVE, 1, interval)
}

/// A notification of the second event model: (emitter, event level, event index), no exception, the data.
pub fn notification_second(emitter: u32, data: &[u8]) -> Vec<u8> {
    let mut record = Writer::default().long(data.len() as u32 + 13).long(emitter).short(1).short(1).byte(0).0;
    record.extend(data);
    message(kind::NOTIFICATION_SECOND, 1, &record)
}

/// A notification of the first event model: the subscriber's object and method, its context, the event, the data.
pub fn notification_first(subscriber: (u32, u16, u16), context: &[u8], emitter: u32, data: &[u8]) -> Vec<u8> {
    let mut body = Writer::default().long(subscriber.0).short(subscriber.1).short(subscriber.2).byte(2).short(context.len() as u16).0;
    body.extend(context);
    let mut record = Writer::default().long(emitter).short(1).short(1).0;
    record.extend(data);
    body.extend(record);
    let mut record = Writer::default().long(body.len() as u32 + 4).0;
    record.extend(body);
    message(kind::NOTIFICATION, 1, &record)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_reads_and_a_part_waits() {
        let mut record = Writer::default().long(17).long(7).long(100).short(3).short(5).byte(0).0;
        let whole = message(kind::COMMAND_RESPONSE_REQUIRED, 1, &record);
        record.clear();
        let mut received = whole[..whole.len() - 1].to_vec();
        assert_eq!(take(&mut received), Ok(None));
        received.push(*whole.last().unwrap());
        let (found, count, records) = take(&mut received).unwrap().unwrap();
        assert_eq!(found, kind::COMMAND_RESPONSE_REQUIRED);
        assert_eq!(commands(count, &records).unwrap(), vec![Command { handle: 7, target: 100, level: 3, index: 5, parameters: vec![] }]);
        assert!(received.is_empty());
    }

    #[test]
    fn a_string_counts_code_points() {
        let written = Writer::default().string("FADERS 3 · LEVEL").0;
        assert_eq!(written[1], 16);
        assert_eq!(Reader(&written).string().unwrap(), "FADERS 3 · LEVEL");
    }
}
