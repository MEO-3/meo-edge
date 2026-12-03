use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum Capability {
    Generic = 0,
    Switch = 1,
    Brightness = 2,
    Hue = 3,
    Saturation = 4,
    Temperature = 5,
    Humidity = 6,
}
