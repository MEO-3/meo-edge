use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rmqtt::context::ServerContext;
use rmqtt::net::Builder;
use rmqtt::server::MqttServer;
use tokio::task::JoinSet;

use crate::api;
use crate::entity::Device;
use crate::service::Services;
use crate::store::Store;
use crate::transport::mqtt;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

// Debug builds keep the database under the working directory, so `make run` needs no root.
const DB_PATH: &str = if cfg!(debug_assertions) {
    "./data/meo.db"
} else {
    "/var/lib/meo-edge/meo.db"
};

/// The edge application: owns the services and runs the MQTT broker plus the configured entry points.
pub struct Edge {
    services: Arc<Services>,
    http_addr: Option<SocketAddr>,
    unix_path: Option<PathBuf>,
}

/// Builds an [`Edge`]; only the entry points configured here are started.
#[derive(Default)]
pub struct EdgeBuilder {
    http_addr: Option<SocketAddr>,
    unix_path: Option<PathBuf>,
}

impl EdgeBuilder {
    #[must_use]
    pub fn with_http(mut self, addr: SocketAddr) -> Self {
        self.http_addr = Some(addr);
        self
    }

    #[must_use]
    pub fn with_unix(mut self, path: impl Into<PathBuf>) -> Self {
        self.unix_path = Some(path.into());
        self
    }

    /// Opens the database and creates the services.
    ///
    /// # Errors
    ///
    /// Returns an error if the database cannot be opened or its tables created.
    pub fn build(self) -> Result<Edge> {
        let store = Store::new(DB_PATH)?;
        store.init::<Device>()?;
        tracing::info!("database at {DB_PATH}");
        Ok(Edge {
            services: Arc::new(Services::new(Arc::new(Mutex::new(store)))),
            http_addr: self.http_addr,
            unix_path: self.unix_path,
        })
    }
}

impl Edge {
    #[must_use]
    pub fn builder() -> EdgeBuilder {
        EdgeBuilder::default()
    }

    #[must_use]
    pub fn services(&self) -> Arc<Services> {
        self.services.clone()
    }

    /// Runs the MQTT broker and the configured entry points until the first one stops.
    ///
    /// # Errors
    ///
    /// Returns an error if the broker or an entry point fails to bind, or stops with an error.
    pub async fn run(self) -> Result<()> {
        let services = self.services;

        let mut servers: JoinSet<Result<()>> = JoinSet::new();

        let scx = ServerContext::new().build().await;
        let broker = MqttServer::new(scx)
            .listener(
                Builder::new()
                    .name("tcp")
                    .laddr(SocketAddr::from(([0, 0, 0, 0], mqtt::PORT)))
                    .bind()?
                    .tcp()?,
            )
            .build();
        servers.spawn(async move { Ok(broker.run().await?) });

        if let Some(addr) = self.http_addr {
            let services = services.clone();
            servers.spawn(async move {
                let listener = tokio::net::TcpListener::bind(addr).await?;
                tracing::info!("http on {addr}");
                Ok(axum::serve(listener, api::http::router(services)).await?)
            });
        }

        if let Some(path) = self.unix_path {
            let services = services.clone();
            tracing::info!("unix api on {}", path.display());
            servers.spawn(async move { Ok(api::unix::serve(&path, services).await?) });
        }

        // The first server to stop, cleanly or not, stops the edge; dropping the set aborts the rest.
        if let Some(result) = servers.join_next().await {
            result??;
        }
        Ok(())
    }
}
