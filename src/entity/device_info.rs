use serde::{Deserialize, Serialize};

use crate::define::Capability;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub mac_addr: Option<String>,
    pub model: String,
    pub fw_version: String,
    pub caps: Vec<Capability>,
}
