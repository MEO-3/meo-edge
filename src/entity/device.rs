use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::DeviceInfo;
use crate::define::{Source, Transport};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub dev_id: Uuid,
    pub name: Option<String>,
    pub desc: Option<String>,
    pub source: Source,
    pub transport_type: Transport,
    #[serde(flatten)]
    pub info: DeviceInfo,
}
