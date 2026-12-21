use serde::{Deserialize, Serialize};

use crate::define::{ProvisionMethod, ProvisionStatus};
use hub::entity::DeviceInfo;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProvision {
    pub method: ProvisionMethod,
    pub addr: String,
    pub status: ProvisionStatus,
    pub message: Option<String>,
    pub info: Option<DeviceInfo>,
}
