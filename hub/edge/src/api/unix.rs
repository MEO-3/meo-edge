use std::os::unix::fs::FileTypeExt;
use std::path::Path;
use std::sync::Arc;

use tokio::net::UnixListener;

use crate::api::http;
use crate::service::Services;

/// Serves the HTTP API over a Unix domain socket at `path`.
///
/// # Errors
///
/// Returns an error if a stale socket at `path` cannot be removed, the socket cannot be bound,
/// or serving fails.
pub async fn serve(path: &Path, services: Arc<Services>) -> std::io::Result<()> {
    // A socket file left by a previous run makes bind fail; remove it, but never a non-socket file.
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_socket()
    {
        std::fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    axum::serve(listener, http::router(services)).await
}
