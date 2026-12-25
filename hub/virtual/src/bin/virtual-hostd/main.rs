mod cli;
mod daemon;
mod entity;
mod process;
mod store;

use std::path::Path;

// Debug builds keep their data under the working directory, so they need no root.
const DATA_DIR: &str = if cfg!(debug_assertions) {
    "./data/virtual-hostd"
} else {
    "/var/lib/virtual-hostd"
};
const DB_FILE: &str = "hostd.db";
const SOCKET_PATH: &str = "/tmp/virtual-hostd.sock";

#[tokio::main]
async fn main() -> hub::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data_dir = Path::new(DATA_DIR);
    match args.join(" ").as_str() {
        "" => daemon::run(data_dir).await,
        "init" => cli::init(data_dir),
        "version" => {
            println!("virtual-hostd {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        command => cli::send(SOCKET_PATH, command).await,
    }
}
