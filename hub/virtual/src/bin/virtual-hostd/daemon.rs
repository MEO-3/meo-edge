use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rstore::Store;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use crate::entity::Node;
use crate::process::Processes;
use crate::store::init_store;
use crate::{DB_FILE, SOCKET_PATH, cli};

/// What the commands work on.
pub struct State {
    pub store: Store,
    pub processes: Processes,
}

/// Starts the enabled nodes, then serves commands on the Unix socket until it fails.
pub async fn run(data_dir: &Path) -> hub::Result<()> {
    if !data_dir.join(DB_FILE).exists() {
        return Err("not set up yet; run `virtual-hostd init` first".into());
    }
    let mut state = State {
        store: init_store(data_dir)?,
        processes: Processes::default(),
    };

    // A socket file left by a previous run makes bind fail.
    let _ = std::fs::remove_file(SOCKET_PATH);
    let listener = UnixListener::bind(SOCKET_PATH)?;

    for node in state.store.read_all::<Node>()? {
        if node.enabled
            && let Err(e) = state.processes.start(node.id)
        {
            eprintln!("node {}: {e}", node.id);
        }
    }

    let state = Arc::new(Mutex::new(state));
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(serve(stream, state.clone()));
    }
}

/// Answers each line a client sends, until it disconnects.
async fn serve(stream: UnixStream, state: Arc<Mutex<State>>) -> std::io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        let state = state.clone();
        // SQLite and stopping a node block, so commands run off the async workers.
        let reply = tokio::task::spawn_blocking(move || {
            cli::handle(
                &mut state.lock().unwrap_or_else(PoisonError::into_inner),
                &line,
            )
        })
        .await?;
        writer.write_all(reply.as_bytes()).await?;
    }
    Ok(())
}
