use serde::{Deserialize, Serialize};

use hub::entity::DeviceInfo;

use super::{ProvisionMethod, ProvisionStatus};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProvision {
    pub method: ProvisionMethod,
    pub addr: String,
    pub status: ProvisionStatus,
    pub message: Option<String>,
    pub info: Option<DeviceInfo>,
}
