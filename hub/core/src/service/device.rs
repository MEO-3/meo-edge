use std::sync::Arc;

use uuid::Uuid;

use crate::Result;
use crate::entity::Device;
use crate::persistence::Persistence;

/// The hub's devices: the one entry point for reading and changing them.
#[derive(Clone)]
pub struct Registry {
    persistence: Arc<dyn Persistence>,
}

impl Registry {
    pub fn new(persistence: Arc<dyn Persistence>) -> Self {
        Self { persistence }
    }

    /// # Errors
    ///
    /// Returns an error if the devices cannot be read.
    pub async fn list(&self) -> Result<Vec<Device>> {
        self.persistence.list().await
    }

    /// # Errors
    ///
    /// Returns an error if the device cannot be read.
    pub async fn get(&self, dev_id: Uuid) -> Result<Option<Device>> {
        self.persistence.get(dev_id).await
    }

    /// # Errors
    ///
    /// Returns an error if the device cannot be read.
    pub async fn find_by_mac(&self, mac_addr: &str) -> Result<Option<Device>> {
        self.persistence.find_by_mac(mac_addr).await
    }

    /// Adds or updates a device.
    ///
    /// # Errors
    ///
    /// Returns an error if the device cannot be written.
    pub async fn insert(&self, device: Device) -> Result<()> {
        self.persistence.upsert(device).await
    }

    /// Removes a device; removing an unknown device is not an error.
    ///
    /// # Errors
    ///
    /// Returns an error if the device cannot be deleted.
    pub async fn remove(&self, dev_id: Uuid) -> Result<()> {
        self.persistence.remove(dev_id).await
    }
}
