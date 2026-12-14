//! `CurrentRecruiter`: an axum extractor for "the logged-in recruiter".
//!
//! A handler that takes `CurrentRecruiter` as an argument only runs if the request
//! carries a valid Cognito access token (`Authorization: Bearer <token>`) for a
//! recruiter we know. Otherwise the request ends with 401 or 403 before the handler.

use axum::{extract::FromRequestParts, http::request::Parts};
use uuid::Uuid;

use crate::{error::ApiError, jwt::TokenError, AppState};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CurrentRecruiter {
    pub id: Uuid,
    pub company_id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
}

impl FromRequestParts<AppState> for CurrentRecruiter {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let verifier = state
            .jwt
            .as_ref()
            .ok_or_else(|| ApiError::Unavailable("login is not configured".into()))?;

        let token = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or_else(|| ApiError::Unauthorized("missing bearer token".into()))?;

        let claims = verifier.verify(token).await.map_err(|error| match error {
            TokenError::Invalid => ApiError::Unauthorized("invalid or expired token".into()),
            TokenError::Keys(_) => ApiError::Internal(error.into()),
        })?;

        // The company always comes from our database, never from the request.
        sqlx::query_as(
            "SELECT id, company_id, email, name, role FROM org.recruiters WHERE cognito_sub = $1",
        )
        .bind(&claims.sub)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| ApiError::Forbidden("no recruiter account for this login".into()))
    }
}
