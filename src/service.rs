pub mod device;
mod error;

use std::sync::{Arc, Mutex};

pub use error::{Error, Result};

use crate::store::Store;

/// Facade over the edge's business services; what `api` handlers receive as state.
pub struct Services {
    pub device: device::Registry,
}

impl Services {
    pub fn new(store: Arc<Mutex<Store>>) -> Self {
        Self {
            device: device::Registry::new(store),
        }
    }
}
