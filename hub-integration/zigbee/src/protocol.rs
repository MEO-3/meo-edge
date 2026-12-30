//! The Zigbee Cluster Library (ZCL): how a hub and a Zigbee device talk to each other.

mod attribute;
mod client;
mod frame;

pub use attribute::{Attributes, EnumAttribute};
pub use client::Client;
pub use frame::Frame;

pub mod basic {
    pub const CLUSTER: u16 = 0;
    pub const MANUFACTURER: u16 = 4;
    pub const MODEL: u16 = 5;
}

pub mod on_off {
    pub const CLUSTER: u16 = 6;
}
