use std::sync::Arc;

use axum::Router;
use axum::routing::get;

use crate::service::Services;

pub fn router(services: Arc<Services>) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .with_state(services)
}
