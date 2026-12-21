use std::os::unix::fs::FileTypeExt;
use std::path::Path;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path as UrlPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Serialize;
use serde_json::Value;
use tokio::net::UnixListener;

use crate::service::Services;

/// Serves the edge's API over a Unix domain socket at `path`.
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
    axum::serve(listener, router(services)).await
}

fn router(services: Arc<Services>) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/addons", get(list_addons))
        .route("/addons/{id}/actions/{action}", post(call_action))
        .with_state(services)
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn error(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(ErrorBody {
            error: message.into(),
        }),
    )
        .into_response()
}

async fn list_addons(State(services): State<Arc<Services>>) -> Response {
    Json(services.addons.manifests()).into_response()
}

// An empty body is the same as `null`, so actions without input need no body.
async fn call_action(
    State(services): State<Arc<Services>>,
    UrlPath((id, action)): UrlPath<(String, String)>,
    body: Bytes,
) -> Response {
    let Some(addon) = services.addons.get(&id) else {
        return error(StatusCode::NOT_FOUND, format!("no addon {id}"));
    };
    if !addon.manifest().has_action(&action) {
        return error(
            StatusCode::NOT_FOUND,
            format!("{id} has no action {action}"),
        );
    }
    let input = if body.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&body) {
            Ok(input) => input,
            Err(e) => return error(StatusCode::BAD_REQUEST, format!("invalid JSON: {e}")),
        }
    };
    match addon.call(&action, input).await {
        Ok(output) => Json(output).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}
