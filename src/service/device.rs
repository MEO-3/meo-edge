use std::sync::{Arc, Mutex, PoisonError};

use uuid::Uuid;

use crate::entity::Device;
use crate::service::Result;
use crate::store::{self, Filter, Store};

/// The edge's devices, stored in SQLite.
#[derive(Clone)]
pub struct Registry {
    store: Arc<Mutex<Store>>,
}

impl Registry {
    pub fn new(store: Arc<Mutex<Store>>) -> Self {
        Self { store }
    }

    /// # Errors
    ///
    /// Returns an error if the devices cannot be read from the store.
    pub async fn list(&self) -> Result<Vec<Device>> {
        self.call(Store::read_all::<Device>).await
    }

    /// # Errors
    ///
    /// Returns an error if the device cannot be read from the store.
    pub async fn get(&self, dev_id: Uuid) -> Result<Option<Device>> {
        self.call(move |store| {
            let mut found = store.read::<Device>(&[by_id(dev_id)])?;
            Ok(found.pop())
        })
        .await
    }

    /// # Errors
    ///
    /// Returns an error if the device cannot be read from the store.
    pub async fn find_by_mac(&self, mac_addr: &str) -> Result<Option<Device>> {
        let filter = Filter::match_text("mac_addr", mac_addr);
        self.call(move |store| Ok(store.read::<Device>(&[filter])?.pop()))
            .await
    }

    /// Adds or updates a device.
    ///
    /// # Errors
    ///
    /// Returns an error if the device cannot be written to the store.
    pub async fn insert(&self, device: Device) -> Result<()> {
        self.call(move |store| store.upsert(&device)).await
    }

    /// Removes a device; removing an unknown device is not an error.
    ///
    /// # Errors
    ///
    /// Returns an error if the device cannot be deleted from the store.
    pub async fn remove(&self, dev_id: Uuid) -> Result<()> {
        self.call(move |store| store.delete::<Device>(&[by_id(dev_id)]))
            .await
    }

    // SQLite blocks, so store calls run off the async workers.
    async fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Store) -> store::Result<T> + Send + 'static,
    ) -> Result<T> {
        let store = self.store.clone();
        let value = tokio::task::spawn_blocking(move || {
            f(&store.lock().unwrap_or_else(PoisonError::into_inner))
        })
        .await??;
        Ok(value)
    }
}

fn by_id(dev_id: Uuid) -> Filter {
    Filter::match_text("dev_id", dev_id.to_string())
}
