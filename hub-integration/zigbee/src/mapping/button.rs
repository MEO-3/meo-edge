use hub::entity::DeviceProp;

use super::Mapping;
use crate::protocol::{Frame, on_off};

pub const TUYA_BUTTON: Mapping = Mapping {
    prop: DeviceProp::BUTTON,
    cluster: on_off::CLUSTER,
    decode: decode_tuya,
};

const TUYA_PRESS: u8 = 0xfd;

fn decode_tuya(frame: &Frame<'_>) -> Option<i16> {
    let is_press = frame.is_cluster_command && frame.command == TUYA_PRESS;
    match frame.payload {
        // Tuya counts single, double, long from 0, and `PropType::Button` from 1.
        [kind @ 0..=2, ..] if is_press => Some(i16::from(*kind) + 1),
        _ => None,
    }
}
