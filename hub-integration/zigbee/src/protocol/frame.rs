pub const READ: u8 = 0x00;
pub const READ_REPLY: u8 = 0x01;
pub const WRITE: u8 = 0x02;
pub const WRITE_REPLY: u8 = 0x04;
const DEFAULT_REPLY: u8 = 0x0b;

const CLUSTER_COMMAND: u8 = 0x01;
const HAS_MANUFACTURER: u8 = 0x04;
const TO_CLIENT: u8 = 0x08;
const NO_DEFAULT_REPLY: u8 = 0x10;

pub struct Frame<'a> {
    /// Whether the cluster defines `command`; otherwise it is a general one, such as [`READ`].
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

    /// Encodes the standard confirmation that this frame arrived.
    pub fn encode_confirmation(&self) -> Vec<u8> {
        let control = TO_CLIENT | NO_DEFAULT_REPLY;
        vec![control, self.seq, DEFAULT_REPLY, self.command, 0]
    }
}

pub fn encode_general(seq: u8, command: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![NO_DEFAULT_REPLY, seq, command];
    frame.extend(payload);
    frame
}
