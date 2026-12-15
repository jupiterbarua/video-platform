//! core-api: the M1 REST service (organizations, questions, interviews).

pub mod ai;
pub mod auth;
pub mod config;
pub mod error;
pub mod idp;
pub mod invites;
pub mod jwt;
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
    /// Verifies login tokens. `None` when Cognito isn't configured: protected routes answer 503.
    pub jwt: Option<Arc<jwt::JwtVerifier>>,
    /// Writes interview questions with an AI model.
    pub generator: Arc<dyn ai::QuestionGenerator>,
}

/// Builds the HTTP router. Kept separate from `main` so tests can call it directly.
pub fn app(state: AppState) -> Router {
    Router::new()
        .merge(routes::health::router())
        .merge(routes::auth::router())
        .merge(routes::me::router())
        .merge(routes::jobs::router())
        .merge(routes::questions::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
