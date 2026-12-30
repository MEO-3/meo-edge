use hub::entity::DeviceProp;

use crate::zcl::Attribute;

pub struct Model {
    pub props: Vec<DeviceProp>,
    pub join_setting: Attribute,
}

// In mode 0, which a TS004F has after pairing, it sends light commands instead of presses.
const EVENT_MODE: Attribute = Attribute {
    cluster: 6,
    id: 0x8004,
    value: 1,
};

// The model alone is ambiguous: Tuya also sells a knob as TS004F.
pub fn find(manufacturer: &str, model: &str) -> Option<Model> {
    match (manufacturer, model) {
        // MOES 4-button scene switch
        ("_TZ3000_xabckq1v", "TS004F") => Some(Model {
            props: vec![DeviceProp::BUTTON; 4],
            join_setting: EVENT_MODE,
        }),
        _ => None,
    }
}
