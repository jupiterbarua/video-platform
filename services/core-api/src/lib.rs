//! core-api: the M1 REST service (organizations, questions, interviews).
//! This skeleton only has the health endpoints; features arrive in Sprint 2+.

pub mod config;
pub mod invites;
pub mod routes;

use axum::Router;
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

/// Shared state handed to every request handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

/// Builds the HTTP router. Kept separate from `main` so tests can call it directly.
pub fn app(state: AppState) -> Router {
    Router::new()
        .merge(routes::health::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
