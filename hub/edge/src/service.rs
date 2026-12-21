use std::sync::Arc;

use hub::Persistence;
use hub::service::device::Registry;
use hub::transport::ble::Ble;
use hub_integration_meo::Provisioner;

/// Facade over the edge's business services; what `api` handlers receive as state.
pub struct Services {
    pub devices: Registry,
    pub provision: Provisioner,
}

impl Services {
    pub fn new(persistence: Arc<dyn Persistence>, ble: Arc<dyn Ble>) -> Self {
        let devices = Registry::new(persistence);
        Self {
            provision: Provisioner::new(devices.clone(), ble),
            devices,
        }
    }
}
