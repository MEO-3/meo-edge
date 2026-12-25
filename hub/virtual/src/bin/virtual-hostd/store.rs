use std::path::Path;

use rstore::Store;

use crate::DB_FILE;
use crate::entity::Node;

/// Opens the database and creates the tables.
pub fn init_store(data_dir: &Path) -> hub::Result<Store> {
    let store = Store::new(data_dir.join(DB_FILE))?;
    store.init::<Node>()?;
    Ok(store)
}
