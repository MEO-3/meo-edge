use std::collections::HashMap;
use std::sync::Arc;

use crate::Result;
use crate::integration::Integration;
use crate::service::AddonService;

/// The integrations registered with the hub, by addon id.
#[derive(Clone, Default)]
pub struct IntegrationService {
    integrations: HashMap<&'static str, Arc<dyn Integration>>,
}

impl IntegrationService {
    /// Registers `integration`, and adds it to `addons` so its actions can be called.
    ///
    /// # Errors
    ///
    /// Returns an error if an addon with the same id is already registered.
    pub fn register(
        &mut self,
        integration: Arc<dyn Integration>,
        addons: &mut AddonService,
    ) -> Result<()> {
        addons.register(integration.clone())?;
        self.integrations
            .insert(integration.manifest().id, integration);
        Ok(())
    }

    /// Spawns each integration's worker; a worker that stops is logged, not restarted.
    pub fn start(&self) {
        for (&id, integration) in &self.integrations {
            let integration = integration.clone();
            tokio::spawn(async move {
                match integration.run().await {
                    Ok(()) => tracing::debug!("integration {id} worker finished"),
                    Err(error) => tracing::error!("integration {id} worker failed: {error}"),
                }
            });
        }
    }
}
