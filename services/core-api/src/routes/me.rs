//! `GET /me`: the logged-in recruiter and their company.

use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;
use uuid::Uuid;

use crate::{auth::CurrentRecruiter, error::ApiError, AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/me", get(me))
}

#[derive(Serialize)]
pub struct MeResponse {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub company: Company,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Company {
    pub id: Uuid,
    pub name: String,
}

async fn me(
    State(state): State<AppState>,
    recruiter: CurrentRecruiter,
) -> Result<Json<MeResponse>, ApiError> {
    let company: Company = sqlx::query_as("SELECT id, name FROM org.companies WHERE id = $1")
        .bind(recruiter.company_id)
        .fetch_one(&state.db)
        .await?;

    Ok(Json(MeResponse {
        id: recruiter.id,
        email: recruiter.email,
        name: recruiter.name,
        role: recruiter.role,
        company,
    }))
}
