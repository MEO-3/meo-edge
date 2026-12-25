use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use crate::service::NodeService;
use crate::store::init_store;
use crate::{DB_FILE, SOCKET_PATH, cli};

/// Starts the enabled nodes and serves commands on the Unix socket.
pub async fn run(data_dir: &Path) -> hub::Result<()> {
    if !data_dir.join(DB_FILE).exists() {
        return Err("not set up yet; run `virtual-hostd init` first".into());
    }
    let mut nodes = NodeService::new(init_store(data_dir)?);

    // Remove the old socket file, or bind fails.
    let _ = std::fs::remove_file(SOCKET_PATH);
    let listener = UnixListener::bind(SOCKET_PATH)?;

    nodes.start_enabled()?;
    let nodes = Arc::new(Mutex::new(nodes));
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(serve(stream, nodes.clone()));
    }
}

/// Answers the commands of one client.
async fn serve(stream: UnixStream, nodes: Arc<Mutex<NodeService>>) -> std::io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        let nodes = nodes.clone();
        // Commands block, so use a blocking thread.
        let reply = tokio::task::spawn_blocking(move || {
            cli::handle(
                &mut nodes.lock().unwrap_or_else(PoisonError::into_inner),
                &line,
            )
        })
        .await?;
        writer.write_all(reply.as_bytes()).await?;
    }
    Ok(())
}
