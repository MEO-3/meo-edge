//! Turns what Zigbee devices send into values of their props. Each kind of value has its own file.

mod button;

use hub::entity::DeviceProp;

use crate::protocol::Frame;

pub use button::TUYA_BUTTON;

pub struct Mapping {
    pub prop: DeviceProp,
    pub cluster: u16,
    /// Returns `None` if the frame holds no value for the prop.
    pub decode: fn(&Frame<'_>) -> Option<i16>,
}
