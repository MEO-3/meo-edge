//! What Tuya devices do differently from the Zigbee standard.

use crate::protocol::{EnumAttribute, basic, on_off};

// Zigbee2MQTT reads exactly this list, in this order, to make Tuya devices start reporting.
pub const FIRST_READ: [u16; 6] = [basic::MANUFACTURER, 0, 1, basic::MODEL, 7, 0xfffe];

// In mode 0, which a TS004F has after pairing, it sends light commands instead of presses.
pub const EVENT_MODE: EnumAttribute = EnumAttribute {
    cluster: on_off::CLUSTER,
    id: 0x8004,
    value: 1,
};
