use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use crate::store::init_store;

/// Sets up `data_dir` for the daemon. Keeps what is already there, so it is safe to run again.
pub fn init(data_dir: &Path) -> hub::Result<()> {
    // Only the owner gets in: the nodes' data is private.
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data_dir.join("nodes"))?;
    init_store(data_dir)?;
    println!("initialized {}", data_dir.display());
    Ok(())
}
