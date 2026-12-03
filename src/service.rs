pub mod device;
mod error;
pub mod provision;

use std::sync::{Arc, Mutex};

pub use error::{Error, Result};

use crate::store::Store;

/// Facade over the edge's business services; what `api` handlers receive as state.
pub struct Services {
    pub devices: device::Registry,
    pub provision: provision::Provisioner,
}

impl Services {
    pub fn new(store: Arc<Mutex<Store>>) -> Self {
        let devices = device::Registry::new(store);
        Self {
            provision: provision::Provisioner::new(devices.clone()),
            devices,
        }
    }
}
