use std::sync::Arc;

use crate::service::device;
use crate::transport::ble::Ble;

/// What the hub's environment provides to the addons and integrations built for it.
#[derive(Clone)]
pub struct Context {
    pub devices: device::Registry,
    /// `None` where the environment has no BLE.
    pub ble: Option<Arc<dyn Ble>>,
}
