use serde::{Deserialize, Serialize};

use crate::define::PropType;

/// A device property: its type and access mask, `[type, access]` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prop(pub PropType, pub u8);

impl Prop {
    const WRITE: u8 = 2;

    #[must_use]
    pub fn kind(self) -> PropType {
        self.0
    }

    #[must_use]
    pub fn writable(self) -> bool {
        self.1 & Self::WRITE != 0
    }
}
