use serde::{Deserialize, Serialize};

use super::Prop;
use crate::define::ActType;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub mac_addr: Option<String>,
    pub model: String,
    pub fw_version: String,
    pub props: Vec<Prop>,
    pub acts: Vec<ActType>,
}
