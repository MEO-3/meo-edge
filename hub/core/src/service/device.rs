use std::sync::Arc;

use tokio::sync::broadcast;

use crate::Result;
use crate::entity::{Device, DeviceEvent};
use crate::persistence::Persistence;

const EVENT_BACKLOG: usize = 256;

/// The hub's devices: the one entry point for reading and changing them.
#[derive(Clone)]
pub struct DeviceService {
    persistence: Arc<dyn Persistence>,
    events: broadcast::Sender<DeviceEvent>,
}

impl DeviceService {
    pub fn new(persistence: Arc<dyn Persistence>) -> Self {
        Self {
            persistence,
            events: broadcast::channel(EVENT_BACKLOG).0,
        }
    }

    /// Receives the events sent after this call.
    #[must_use]
    pub fn events(&self) -> broadcast::Receiver<DeviceEvent> {
        self.events.subscribe()
    }

    /// Sends a [`DeviceEvent::Notify`].
    pub fn notify(&self, elm_id: u16, prop: u8, value: i16) {
        self.send(DeviceEvent::Notify {
            elm_id,
            prop,
            value,
        });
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
    pub async fn get(&self, elm_id: u16) -> Result<Option<Device>> {
        self.persistence.get(elm_id).await
    }

    /// Returns an id for a new device, and never the same one again.
    ///
    /// # Errors
    ///
    /// Returns an error if all ids are used or the id cannot be saved.
    pub async fn next_elm_id(&self) -> Result<u16> {
        self.persistence.next_elm_id().await
    }

    /// Adds or updates a device.
    ///
    /// # Errors
    ///
    /// Returns an error if the device cannot be written.
    pub async fn insert(&self, device: Device) -> Result<()> {
        self.persistence.upsert(device).await?;
        self.send(DeviceEvent::Changed);
        Ok(())
    }

    /// Removes a device; removing an unknown device is not an error.
    ///
    /// # Errors
    ///
    /// Returns an error if the device cannot be deleted.
    pub async fn remove(&self, elm_id: u16) -> Result<()> {
        self.persistence.remove(elm_id).await?;
        self.send(DeviceEvent::Changed);
        Ok(())
    }

    fn send(&self, event: DeviceEvent) {
        // An error only means that there are no receivers.
        let _ = self.events.send(event);
    }
}
