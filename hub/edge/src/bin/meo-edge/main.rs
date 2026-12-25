use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use tokio::task::JoinSet;

use hub::entity::{HubInfo, HubType};
use hub::service::DeviceService;
use hub::transport::mqtt;
use hub::{Hub, HubContext};
use hub_edge::api;
use hub_edge::store::Sqlite;
use hub_edge::transport::{Broker, Central};
use hub_integration_meo::Meo;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T> = std::result::Result<T, Error>;

// Debug builds keep the database under the working directory, so `make run` needs no root.
const DB_PATH: &str = if cfg!(debug_assertions) {
    "./data/meo.db"
} else {
    "/var/lib/meo-edge/meo.db"
};
const SOCKET_PATH: &str = "/tmp/meo-edge.sock";

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let persistence = Sqlite::open(DB_PATH)?;
    tracing::info!("database at {DB_PATH}");
    let info = HubInfo {
        id: persistence.hub_id()?,
        hub_type: HubType::Edge,
    };
    tracing::info!("hub id {}", info.id);

    // Nothing subscribes to GATT notifications yet, so they have no receiver.
    let (events, _) = tokio::sync::mpsc::unbounded_channel();
    let ble = Central::new(events);
    let broker = Arc::new(Broker::new().await);
    let mut hub = Hub::new(HubContext {
        info,
        devices: DeviceService::new(Arc::new(persistence)),
        ble: Some(Arc::new(ble)),
        mqtt: Some(broker.clone()),
    });
    hub.register(Arc::new(Meo::new(&hub.context)))?;
    hub.integrations.start();
    let hub = Arc::new(hub);

    let mut servers: JoinSet<Result<()>> = JoinSet::new();
    let addr = SocketAddr::from(([0, 0, 0, 0], mqtt::PORT));
    servers.spawn(async move { broker.serve(addr).await });
    tracing::info!("unix api on {SOCKET_PATH}");
    servers.spawn(async move { Ok(api::unix::serve(Path::new(SOCKET_PATH), hub).await?) });

    // The first server to stop, cleanly or not, stops the edge; dropping the set aborts the rest.
    if let Some(result) = servers.join_next().await {
        result??;
    }
    Ok(())
}
