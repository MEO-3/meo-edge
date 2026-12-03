use serde::{Deserialize, Serialize};

use super::DeviceCapability;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub mac_addr: String,
    pub model: String,
    pub fw_version: String,
    pub caps: Vec<DeviceCapability>,
}
