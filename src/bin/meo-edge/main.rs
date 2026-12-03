use std::net::SocketAddr;

use meo_edge::Edge;
use meo_edge::app::Result;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    Edge::builder()
        .with_http(SocketAddr::from(([0, 0, 0, 0], 3330)))
        .with_unix("/tmp/meo-edge.sock")
        .build()?
        .run()
        .await
}
