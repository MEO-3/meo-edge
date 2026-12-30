use serde::{Deserialize, Serialize};

use super::{ActType, DeviceProp};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub mac_addr: Option<String>,
    pub manufacturer: Option<String>,
    /// `None` while a new Zigbee device has not reported its model.
    pub model: Option<String>,
    pub fw_version: String,
    pub props: Vec<DeviceProp>,
    pub acts: Vec<ActType>,
}
