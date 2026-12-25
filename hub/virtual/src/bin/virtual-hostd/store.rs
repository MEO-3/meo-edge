use std::path::Path;

use rstore::Store;

use crate::DB_FILE;
use crate::entity::Node;

/// Opens the database in `data_dir`, creating what is missing in it.
pub fn init_store(data_dir: &Path) -> hub::Result<Store> {
    let store = Store::new(data_dir.join(DB_FILE))?;
    store.init::<Node>()?;
    Ok(store)
}
