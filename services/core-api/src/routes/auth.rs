//! `POST /auth/signup`: redeem an invite code, create the company (for a new-company
//! invite), the recruiter and their Cognito login. Everything happens in one
//! database transaction: if Cognito fails, nothing is stored.

use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::ApiError, idp::IdpError, invites::hash_code, AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/auth/signup", post(signup))
}

#[derive(Debug, Deserialize)]
pub struct SignupRequest {
    pub invite_code: String,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct SignupResponse {
    pub recruiter_id: Uuid,
    pub company_id: Uuid,
    pub role: String,
    pub email: String,
    pub message: &'static str,
}

#[derive(sqlx::FromRow)]
struct Invite {
    code_hash: String,
    company_name: Option<String>,
    company_id: Option<Uuid>,
    role: String,
}

async fn signup(
    State(state): State<AppState>,
    Json(request): Json<SignupRequest>,
) -> Result<(StatusCode, Json<SignupResponse>), ApiError> {
    let email = request.email.trim().to_lowercase();
    let name = request.name.trim();
    validate(&email, name)?;

    let mut tx = state.db.begin().await?;

    // FOR UPDATE locks the invite row: two signups with the same code can't both win.
    let invite: Invite = sqlx::query_as(
        "SELECT code_hash, company_name, company_id, role FROM org.invite_codes
         WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()
         FOR UPDATE",
    )
    .bind(hash_code(&request.invite_code))
    .fetch_optional(&mut *tx)
    .await?
    // One message for unknown, used and expired codes: no hints for guessing.
    .ok_or_else(|| ApiError::BadRequest("invalid or expired invite code".into()))?;

    let company_id: Uuid = match (invite.company_id, invite.company_name.as_deref()) {
        (Some(id), _) => id,
        (None, Some(company_name)) => {
            sqlx::query_scalar("INSERT INTO org.companies (name) VALUES ($1) RETURNING id")
                .bind(company_name)
                .fetch_one(&mut *tx)
                .await?
        }
        (None, None) => return Err(anyhow::anyhow!("invite without company").into()),
    };

    let recruiter_id: Uuid = sqlx::query_scalar(
        "INSERT INTO org.recruiters (company_id, email, name, role)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(company_id)
    .bind(&email)
    .bind(name)
    .bind(&invite.role)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| match &error {
        sqlx::Error::Database(db) if db.is_unique_violation() => {
            ApiError::Conflict("this email is already registered".into())
        }
        _ => error.into(),
    })?;

    // Last step that can fail outside the database: if Cognito says no, the
    // transaction is dropped without commit and rolls back.
    let cognito_sub =
        state
            .idp
            .create_user(&email, company_id)
            .await
            .map_err(|error| match error {
                IdpError::UserExists => {
                    ApiError::Conflict("this email is already registered".into())
                }
                IdpError::NotConfigured => ApiError::Unavailable(error.to_string()),
                IdpError::Other(_) => ApiError::Internal(error.into()),
            })?;

    sqlx::query("UPDATE org.recruiters SET cognito_sub = $1 WHERE id = $2")
        .bind(&cognito_sub)
        .bind(recruiter_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("UPDATE org.invite_codes SET used_at = now(), used_by = $1 WHERE code_hash = $2")
        .bind(recruiter_id)
        .bind(&invite.code_hash)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    tracing::info!(%recruiter_id, %company_id, role = %invite.role, "recruiter signed up");

    Ok((
        StatusCode::CREATED,
        Json(SignupResponse {
            recruiter_id,
            company_id,
            role: invite.role,
            email,
            message: "Check your email for a temporary password.",
        }),
    ))
}

fn validate(email: &str, name: &str) -> Result<(), ApiError> {
    let valid_email = email.len() <= 254
        && matches!(email.split_once('@'), Some((local, domain))
            if !local.is_empty() && domain.contains('.') && !domain.starts_with('.'));
    if !valid_email {
        return Err(ApiError::BadRequest(
            "a valid email address is required".into(),
        ));
    }
    if name.is_empty() || name.chars().count() > 200 {
        return Err(ApiError::BadRequest(
            "name must be 1 to 200 characters".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn accepts_a_normal_signup() {
        assert!(validate("anna@acme.de", "Anna Schmidt").is_ok());
    }

    #[test]
    fn rejects_bad_emails_and_names() {
        for email in ["", "anna", "@acme.de", "anna@", "anna@acme", "anna@.de"] {
            assert!(
                validate(email, "Anna").is_err(),
                "{email} should be rejected"
            );
        }
        assert!(validate("anna@acme.de", "").is_err());
        assert!(validate("anna@acme.de", &"x".repeat(201)).is_err());
    }
}
