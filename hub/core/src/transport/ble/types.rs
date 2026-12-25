use std::time::Duration;

use serde::Serialize;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BleDevice {
    pub address: String,
    pub name: Option<String>,
    pub rssi: Option<i16>,
    pub service_uuids: Vec<Uuid>,
    pub connected: bool,
    pub paired: bool,
    pub trusted: bool,
}

#[derive(Clone, Debug)]
pub struct ScanParams {
    pub timeout: Duration,
    pub name_prefix: Option<String>,
    pub service_uuid: Option<Uuid>,
}

impl Default for ScanParams {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(8),
            name_prefix: None,
            service_uuid: None,
        }
    }
}

/// A GATT characteristic within its service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Characteristic {
    pub service_uuid: Uuid,
    pub uuid: Uuid,
}
