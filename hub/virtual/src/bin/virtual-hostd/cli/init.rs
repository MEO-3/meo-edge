use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use crate::broker::MqttConf;
use crate::store::init_store;

pub fn init(data_dir: &Path) -> hub::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data_dir.join("nodes"))?;
    init_store(data_dir)?;
    let conf = MqttConf::init(data_dir)?;
    println!("initialized {}", data_dir.display());
    println!("proxy username: {}", conf.username);
    println!("proxy password: {}", conf.password);
    Ok(())
}
