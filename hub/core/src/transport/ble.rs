pub mod error;
pub mod types;

use futures_util::future::BoxFuture;

pub use error::{Error, Result};
use types::{BleDevice, DeviceParams, GattParams, GattValue, GattWriteParams, ScanParams};

/// A BLE central; each environment provides its own.
pub trait Ble: Send + Sync {
    /// Scans for nearby devices matching `params`.
    fn scan(&self, params: ScanParams) -> BoxFuture<'_, Result<Vec<BleDevice>>>;

    fn connect(&self, params: DeviceParams) -> BoxFuture<'_, Result<BleDevice>>;

    fn disconnect(&self, params: DeviceParams) -> BoxFuture<'_, Result<()>>;

    /// Reads a GATT characteristic.
    fn read(&self, params: GattParams) -> BoxFuture<'_, Result<GattValue>>;

    /// Writes a GATT characteristic.
    fn write(&self, params: GattWriteParams) -> BoxFuture<'_, Result<()>>;
}
