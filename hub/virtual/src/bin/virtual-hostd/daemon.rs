use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use hub::transport::mqtt;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Notify;

use crate::broker::{Broker, MqttConf};
use crate::service::NodeService;
use crate::store::init_store;
use crate::{DB_FILE, SOCKET_PATH, cli};

const MQTT_WS_PORT: u16 = 8083;

pub async fn run(data_dir: &Path) -> hub::Result<()> {
    if !data_dir.join(DB_FILE).exists() {
        return Err("not set up yet; run `virtual-hostd init` first".into());
    }
    let mut nodes = NodeService::new(init_store(data_dir)?);

    let broker = Broker::bind(
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, mqtt::PORT)),
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, MQTT_WS_PORT)),
        MqttConf::read(data_dir)?,
    )
    .await?;

    let _ = std::fs::remove_file(SOCKET_PATH);
    let listener = UnixListener::bind(SOCKET_PATH)?;

    nodes.start_enabled()?;
    let shutdown = Arc::new(Notify::new());
    tokio::select! {
        result = broker.run() => result,
        result = serve_commands(listener, nodes, shutdown.clone()) => result,
        () = shutdown.notified() => Ok(()),
    }
}

async fn serve_commands(
    listener: UnixListener,
    nodes: NodeService,
    shutdown: Arc<Notify>,
) -> hub::Result<()> {
    let nodes = Arc::new(Mutex::new(nodes));
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(serve(stream, nodes.clone(), shutdown.clone()));
    }
}

async fn serve(
    stream: UnixStream,
    nodes: Arc<Mutex<NodeService>>,
    shutdown: Arc<Notify>,
) -> std::io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        if line == "shutdown" {
            writer.write_all(b"ok\n").await?;
            shutdown.notify_one();
            return Ok(());
        }
        let nodes = nodes.clone();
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
