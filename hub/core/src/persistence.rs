use futures_util::future::BoxFuture;

use crate::Result;
use crate::entity::Device;

/// Storage for the hub's devices; each environment provides its own.
pub trait Persistence: Send + Sync {
    fn list(&self) -> BoxFuture<'_, Result<Vec<Device>>>;

    fn get(&self, elm_id: u16) -> BoxFuture<'_, Result<Option<Device>>>;

    /// Returns an id for a new device, and never the same one again.
    fn next_elm_id(&self) -> BoxFuture<'_, Result<u16>>;

    /// Adds or updates a device.
    fn upsert(&self, device: Device) -> BoxFuture<'_, Result<()>>;

    /// Removes a device; removing an unknown device is not an error.
    fn remove(&self, elm_id: u16) -> BoxFuture<'_, Result<()>>;
}
