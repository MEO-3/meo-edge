use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use crate::store::init_store;

/// Creates the data folder and the database.
pub fn init(data_dir: &Path) -> hub::Result<()> {
    // Owner-only, because the data is private.
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data_dir.join("nodes"))?;
    init_store(data_dir)?;
    println!("initialized {}", data_dir.display());
    Ok(())
}
