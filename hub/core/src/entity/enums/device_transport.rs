use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum DeviceTransport {
    Generic = 0,
    Lan = 1,
    Ble = 2,
    Zigbee = 3,
    Lora = 4,
    Matter = 5,
    Rs485 = 20,
    Rs232 = 21,
}
