use serde::{Deserialize, Serialize};

use super::DeviceInfo;
use crate::define::{ProvisionMethod, ProvisionStatus};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProvision {
    pub method: ProvisionMethod,
    pub addr: String,
    pub status: ProvisionStatus,
    pub message: Option<String>,
    pub info: Option<DeviceInfo>,
}
