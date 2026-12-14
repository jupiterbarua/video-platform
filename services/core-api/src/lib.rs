//! core-api: the M1 REST service (organizations, questions, interviews).

pub mod config;
pub mod error;
pub mod idp;
pub mod invites;
pub mod routes;

use std::sync::Arc;

use axum::Router;
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

/// Shared state handed to every request handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub idp: Arc<dyn idp::IdentityProvider>,
}

/// Builds the HTTP router. Kept separate from `main` so tests can call it directly.
pub fn app(state: AppState) -> Router {
    Router::new()
        .merge(routes::health::router())
        .merge(routes::auth::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
