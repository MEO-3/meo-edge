use serde::{Deserialize, Serialize};

use crate::define::Capability;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCapability {
    #[serde(rename = "type")]
    pub kind: Capability,
    pub name: String,
    pub value: i16,
}
