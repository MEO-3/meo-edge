use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use rmqtt::context::ServerContext;
use rmqtt::net::Builder;
use rmqtt::server::MqttServer;
use tokio::task::JoinSet;

use crate::api;
use crate::service::Services;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

// Devices expect the broker on the standard port.
const MQTT_ADDR: &str = "0.0.0.0:1883";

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

    #[must_use]
    pub fn build(self) -> Edge {
        Edge {
            services: Arc::new(Services {}),
            http_addr: self.http_addr,
            unix_path: self.unix_path,
        }
    }
}

impl Edge {
    #[must_use]
    pub fn builder() -> EdgeBuilder {
        EdgeBuilder::default()
    }

    /// Runs the MQTT broker and the configured entry points until the first one stops.
    ///
    /// # Errors
    ///
    /// Returns an error if the broker or an entry point fails to bind, or stops with an error.
    pub async fn run(self) -> Result<()> {
        let mut servers: JoinSet<Result<()>> = JoinSet::new();

        let scx = ServerContext::new().build().await;
        let broker = MqttServer::new(scx)
            .listener(
                Builder::new()
                    .name("tcp")
                    .laddr(MQTT_ADDR.parse()?)
                    .bind()?
                    .tcp()?,
            )
            .build();
        servers.spawn(async move { Ok(broker.run().await?) });

        if let Some(addr) = self.http_addr {
            let services = self.services.clone();
            servers.spawn(async move {
                let listener = tokio::net::TcpListener::bind(addr).await?;
                tracing::info!("http on {addr}");
                Ok(axum::serve(listener, api::http::router(services)).await?)
            });
        }

        if let Some(path) = self.unix_path {
            let services = self.services.clone();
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
