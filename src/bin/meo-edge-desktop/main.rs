mod devices;
mod provision;

use std::net::SocketAddr;

use meo_edge::Edge;
use meo_edge::app::Result;

slint::include_modules!();

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    // The edge runs on a background runtime; the Slint event loop needs the main thread.
    let runtime = tokio::runtime::Runtime::new()?;
    let edge = Edge::builder()
        .with_http(SocketAddr::from(([0, 0, 0, 0], 3330)))
        .with_unix("/tmp/meo-edge.sock")
        .build()?;
    let services = edge.services();
    runtime.spawn(async move {
        if let Err(error) = edge.run().await {
            tracing::error!("edge stopped: {error}");
        }
    });

    let ui = AppWindow::new()?;
    devices::bind(&ui, runtime.handle(), &services);
    provision::bind(&ui, runtime.handle(), &services);
    ui.run()?;
    Ok(())
}
