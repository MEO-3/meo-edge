use std::net::SocketAddr;

use meo_edge::Edge;

#[tokio::main]
async fn main() -> meo_edge::app::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    Edge::builder()
        .with_http(SocketAddr::from(([0, 0, 0, 0], 7070)))
        .with_unix("/tmp/meo-edge.sock")
        .build()
        .run()
        .await
}
