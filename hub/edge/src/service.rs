use std::sync::Arc;

use hub::service::{addon, device, integration};
use hub::transport::ble::Ble;
use hub::{Context, Persistence};
use hub_integration_meo::Meo;

/// Facade over the edge's business services; what `api` handlers receive as state.
pub struct Services {
    pub devices: device::Registry,
    pub addons: addon::Registry,
    pub integrations: integration::Registry,
}

impl Services {
    /// Builds the edge's context and registers its integrations and addons.
    ///
    /// # Errors
    ///
    /// Returns an error if two addons or integrations share an id.
    pub fn new(persistence: Arc<dyn Persistence>, ble: Arc<dyn Ble>) -> hub::Result<Self> {
        let ctx = Context {
            devices: device::Registry::new(persistence),
            ble: Some(ble),
        };
        let mut addons = addon::Registry::default();
        let mut integrations = integration::Registry::default();
        integrations.register(Arc::new(Meo::new(&ctx)), &mut addons)?;
        Ok(Self {
            devices: ctx.devices,
            addons,
            integrations,
        })
    }
}
