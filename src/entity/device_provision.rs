use serde::{Deserialize, Serialize};

use super::DeviceInfo;
use crate::define::ProvisionStatus;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProvision {
    pub ble_addr: String,
    pub status: ProvisionStatus,
    pub message: Option<String>,
    pub info: Option<DeviceInfo>,
}
