pub mod types;

use futures_util::future::BoxFuture;

use crate::Result;
use types::{BleDevice, Characteristic, ScanParams};

/// A BLE central; each environment provides its own.
pub trait Ble: Send + Sync {
    /// Scans for nearby devices matching `params`.
    fn scan(&self, params: ScanParams) -> BoxFuture<'_, Result<Vec<BleDevice>>>;

    fn connect<'a>(&'a self, address: &'a str) -> BoxFuture<'a, Result<BleDevice>>;

    fn disconnect<'a>(&'a self, address: &'a str) -> BoxFuture<'a, Result<()>>;

    /// Reads a GATT characteristic.
    fn read<'a>(
        &'a self,
        address: &'a str,
        characteristic: Characteristic,
    ) -> BoxFuture<'a, Result<Vec<u8>>>;

    /// Writes a GATT characteristic.
    fn write<'a>(
        &'a self,
        address: &'a str,
        characteristic: Characteristic,
        value: &'a [u8],
    ) -> BoxFuture<'a, Result<()>>;
}
