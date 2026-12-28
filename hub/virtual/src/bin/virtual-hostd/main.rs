mod cli;
mod daemon;
mod entity;
mod service;
mod store;

use std::path::Path;

const DATA_DIR: &str = if cfg!(debug_assertions) {
    "./data/virtual-hostd"
} else {
    "/var/lib/virtual-hostd"
};
const DB_FILE: &str = "hostd.db";
const SOCKET_PATH: &str = "/tmp/virtual-hostd.sock";
const HELP: &str = "\
Runs virtual hubs on this machine, each as a node.

Usage: virtual-hostd [command]

Without a command, runs the daemon.

Commands:
  init           Set up the data folder
  create <name>  Add a node and print its id
  list           Show each node's id, status and name
  start <id>     Start a node, now and whenever the daemon starts
  stop <id>      Stop a node
  delete <id>    Delete a stopped node
  shutdown       Stop the daemon and its nodes
  health         Print ok if the daemon is running
  version        Print the version
  help           Print this help

An id can be shortened to its first characters, at least 4.
";

#[tokio::main]
async fn main() -> hub::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data_dir = Path::new(DATA_DIR);
    match args.join(" ").as_str() {
        "" => daemon::run(data_dir).await,
        "init" => cli::init(data_dir),
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        "version" => {
            println!("virtual-hostd {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        command => cli::send(SOCKET_PATH, command).await,
    }
}
