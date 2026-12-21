use futures_util::future::BoxFuture;
use uuid::Uuid;

use crate::Result;
use crate::entity::Device;

/// Storage for the hub's devices; each environment provides its own.
pub trait Persistence: Send + Sync {
    fn list(&self) -> BoxFuture<'_, Result<Vec<Device>>>;

    fn get(&self, dev_id: Uuid) -> BoxFuture<'_, Result<Option<Device>>>;

    fn find_by_mac<'a>(&'a self, mac_addr: &'a str) -> BoxFuture<'a, Result<Option<Device>>>;

    /// Adds or updates a device.
    fn upsert(&self, device: Device) -> BoxFuture<'_, Result<()>>;

    /// Removes a device; removing an unknown device is not an error.
    fn remove(&self, dev_id: Uuid) -> BoxFuture<'_, Result<()>>;
}
