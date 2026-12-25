use std::sync::Arc;

use crate::entity::HubInfo;
use crate::service::{AddonService, DeviceService, IntegrationService};
use crate::transport::ble::Ble;
use crate::transport::mqtt::Mqtt;
use crate::{Integration, Result};

/// What the hub's environment provides to the addons and integrations built for it.
#[derive(Clone)]
pub struct HubContext {
    pub info: HubInfo,
    pub devices: DeviceService,
    pub ble: Option<Arc<dyn Ble>>,
    pub mqtt: Option<Arc<dyn Mqtt>>,
}

/// A running hub: its context, addons and integrations.
pub struct Hub {
    pub context: HubContext,
    pub addons: AddonService,
    pub integrations: IntegrationService,
}

impl Hub {
    #[must_use]
    pub fn new(context: HubContext) -> Self {
        Self {
            context,
            addons: AddonService::default(),
            integrations: IntegrationService::default(),
        }
    }

    /// Registers `integration` and its actions.
    ///
    /// # Errors
    ///
    /// Returns an error if an addon with the same id is already registered.
    pub fn register(&mut self, integration: Arc<dyn Integration>) -> Result<()> {
        self.integrations.register(integration, &mut self.addons)
    }
}
