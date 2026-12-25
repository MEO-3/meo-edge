mod device;
mod identity;

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::future::BoxFuture;
use hub::Persistence;
use hub::entity::Device;
use rstore::{Filter, Store};
use uuid::Uuid;

use device::Row;

/// The edge's persistence: a SQLite database on the gateway.
#[derive(Clone)]
pub struct Sqlite {
    store: Arc<Mutex<Store>>,
}

impl Sqlite {
    /// Opens the database at `path` and creates its tables.
    ///
    /// # Errors
    ///
    /// Returns an error if the database cannot be opened or its tables created.
    pub fn open(path: impl AsRef<Path>) -> hub::Result<Self> {
        let store = Store::new(path)?;
        store.init::<Row>()?;
        store.init::<identity::Row>()?;
        Ok(Self {
            store: Arc::new(Mutex::new(store)),
        })
    }

    /// The hub's id; created and saved the first time. Blocks, so call it at startup only.
    ///
    /// # Errors
    ///
    /// Returns an error if the id cannot be read or saved.
    pub fn hub_id(&self) -> hub::Result<Uuid> {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(row) = store.read_all::<identity::Row>()?.pop() {
            return Ok(row.0);
        }
        let id = Uuid::new_v4();
        store.upsert(&identity::Row(id))?;
        Ok(id)
    }

    // SQLite blocks, so store calls run off the async workers.
    async fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Store) -> rstore::Result<T> + Send + 'static,
    ) -> hub::Result<T> {
        let store = self.store.clone();
        let value = tokio::task::spawn_blocking(move || {
            f(&store.lock().unwrap_or_else(PoisonError::into_inner))
        })
        .await??;
        Ok(value)
    }
}

impl Persistence for Sqlite {
    fn list(&self) -> BoxFuture<'_, hub::Result<Vec<Device>>> {
        Box::pin(async move {
            let rows = self.call(Store::read_all::<Row>).await?;
            Ok(rows.into_iter().map(|row| row.0).collect())
        })
    }

    fn get(&self, dev_id: Uuid) -> BoxFuture<'_, hub::Result<Option<Device>>> {
        Box::pin(async move {
            let mut found = self
                .call(move |store| store.read::<Row>(&[by_id(dev_id)]))
                .await?;
            Ok(found.pop().map(|row| row.0))
        })
    }

    fn upsert(&self, device: Device) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(self.call(move |store| store.upsert(&Row(device))))
    }

    fn remove(&self, dev_id: Uuid) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(self.call(move |store| store.delete::<Row>(&[by_id(dev_id)])))
    }
}

fn by_id(dev_id: Uuid) -> Filter {
    Filter::match_text("dev_id", dev_id.to_string())
}
