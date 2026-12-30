use serde::{Deserialize, Serialize};

use super::PropType;

/// A device property: its type and access mask, `[type, access]` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceProp(pub PropType, pub u8);

impl DeviceProp {
    const WRITE: u8 = 2;
    const NOTIFY: u8 = 4;

    pub const BUTTON: Self = Self(PropType::Button, Self::NOTIFY);

    #[must_use]
    pub fn kind(self) -> PropType {
        self.0
    }

    #[must_use]
    pub fn writable(self) -> bool {
        self.1 & Self::WRITE != 0
    }
}
