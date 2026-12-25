use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{DeviceInfo, DeviceSource, DeviceTransport};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub dev_id: Uuid,
    pub name: Option<String>,
    pub desc: Option<String>,
    pub source: DeviceSource,
    pub transport_type: DeviceTransport,
    #[serde(flatten)]
    pub info: DeviceInfo,
}
