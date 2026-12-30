pub const READ: u8 = 0x00;
pub const READ_REPLY: u8 = 0x01;
pub const WRITE: u8 = 0x02;
pub const WRITE_REPLY: u8 = 0x04;
const DEFAULT_REPLY: u8 = 0x0b;

const CLUSTER_COMMAND: u8 = 0x01;
const HAS_MANUFACTURER: u8 = 0x04;
const TO_CLIENT: u8 = 0x08;
const NO_DEFAULT_REPLY: u8 = 0x10;

const ENUM8: u8 = 0x30;

pub struct Attribute {
    pub cluster: u16,
    pub id: u16,
    pub value: u8,
}

pub struct Frame<'a> {
    pub is_cluster_command: bool,
    pub seq: u8,
    pub command: u8,
    pub payload: &'a [u8],
}

impl<'a> Frame<'a> {
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        let (&control, rest) = data.split_first()?;
        let rest = match control & HAS_MANUFACTURER {
            0 => rest,
            _ => rest.get(2..)?,
        };
        let [seq, command, payload @ ..] = rest else {
            return None;
        };
        Some(Self {
            is_cluster_command: control & 0x03 == CLUSTER_COMMAND,
            seq: *seq,
            command: *command,
            payload,
        })
    }
}

pub fn general_command(seq: u8, command: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![NO_DEFAULT_REPLY, seq, command];
    frame.extend(payload);
    frame
}

pub fn default_reply(seq: u8, command: u8) -> Vec<u8> {
    let control = TO_CLIENT | NO_DEFAULT_REPLY;
    vec![control, seq, DEFAULT_REPLY, command, 0]
}

pub fn read_payload(ids: &[u16]) -> Vec<u8> {
    ids.iter().flat_map(|id| id.to_le_bytes()).collect()
}

pub fn write_payload(attribute: &Attribute) -> Vec<u8> {
    let [low, high] = attribute.id.to_le_bytes();
    vec![low, high, ENUM8, attribute.value]
}

pub fn find_text(mut payload: &[u8], id: u16) -> Option<String> {
    loop {
        let [low, high, status, rest @ ..] = payload else {
            return None;
        };
        let found = u16::from_le_bytes([*low, *high]);
        if *status != 0 {
            payload = rest;
            continue;
        }
        let (&kind, rest) = rest.split_first()?;
        let (value, rest) = split_value(kind, rest)?;
        if found == id {
            return Some(
                String::from_utf8_lossy(value)
                    .trim_matches('\0')
                    .to_string(),
            );
        }
        payload = rest;
    }
}

fn split_value(kind: u8, data: &[u8]) -> Option<(&[u8], &[u8])> {
    let (len, data) = match kind {
        // In these type IDs, the low 3 bits are the length minus 1.
        0x08..=0x0f | 0x18..=0x2f => (usize::from(kind & 7) + 1, data),
        0x10 | ENUM8 => (1, data),
        0x31 => (2, data),
        0x41 | 0x42 => {
            let (&len, data) = data.split_first()?;
            (usize::from(len), data)
        }
        _ => return None,
    };
    data.split_at_checked(len)
}
