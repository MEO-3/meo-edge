const ENUM8: u8 = 0x30;

/// An attribute of the `enum8` type, with a value to write.
pub struct EnumAttribute {
    pub cluster: u16,
    pub id: u16,
    pub value: u8,
}

impl EnumAttribute {
    pub fn encode(&self) -> Vec<u8> {
        let [low, high] = self.id.to_le_bytes();
        vec![low, high, ENUM8, self.value]
    }
}

/// The payload of a reply to a read.
pub struct Attributes(pub Vec<u8>);

impl Attributes {
    pub fn text(&self, id: u16) -> Option<String> {
        let mut records = self.0.as_slice();
        while let [low, high, status, rest @ ..] = records {
            if *status != 0 {
                records = rest;
                continue;
            }
            let (&kind, rest) = rest.split_first()?;
            let (value, rest) = split_value(kind, rest)?;
            if u16::from_le_bytes([*low, *high]) == id {
                let text = String::from_utf8_lossy(value);
                return Some(text.trim_matches('\0').to_string());
            }
            records = rest;
        }
        None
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
