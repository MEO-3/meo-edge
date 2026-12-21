mod device;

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
        Ok(Self {
            store: Arc::new(Mutex::new(store)),
        })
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
        Box::pin(self.find(by_id(dev_id)))
    }

    fn find_by_mac<'a>(&'a self, mac_addr: &'a str) -> BoxFuture<'a, hub::Result<Option<Device>>> {
        Box::pin(self.find(Filter::match_text("mac_addr", mac_addr)))
    }

    fn upsert(&self, device: Device) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(self.call(move |store| store.upsert(&Row(device))))
    }

    fn remove(&self, dev_id: Uuid) -> BoxFuture<'_, hub::Result<()>> {
        Box::pin(self.call(move |store| store.delete::<Row>(&[by_id(dev_id)])))
    }
}

impl Sqlite {
    async fn find(&self, filter: Filter) -> hub::Result<Option<Device>> {
        let mut found = self.call(move |store| store.read::<Row>(&[filter])).await?;
        Ok(found.pop().map(|row| row.0))
    }
}

fn by_id(dev_id: Uuid) -> Filter {
    Filter::match_text("dev_id", dev_id.to_string())
}
