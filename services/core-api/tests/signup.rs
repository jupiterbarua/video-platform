//! Signup against a real PostgreSQL. Each `#[sqlx::test]` gets its own fresh database
//! with all migrations applied, so tests never see each other's data.
//!
//! Needs DATABASE_URL (a user that may create databases), so the tests are ignored
//! by default. CI runs them with `cargo test -- --include-ignored`.

use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
};
use core_api::{
    app,
    idp::{IdentityProvider, IdpError},
    invites, AppState,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// Stands in for Cognito: succeeds with a fixed sub, or fails like Cognito would.
struct FakeIdp {
    fail: bool,
}

#[async_trait]
impl IdentityProvider for FakeIdp {
    async fn create_user(&self, _email: &str, _company_id: Uuid) -> Result<String, IdpError> {
        if self.fail {
            Err(IdpError::Other("Cognito is down".into()))
        } else {
            Ok(format!("sub-{}", Uuid::new_v4()))
        }
    }
}

async fn signup(db: &PgPool, fail_idp: bool, body: Value) -> (StatusCode, Value) {
    let state = AppState {
        db: db.clone(),
        idp: Arc::new(FakeIdp { fail: fail_idp }),
        jwt: None,
        generator: Arc::new(core_api::ai::DisabledGenerator),
    };
    let request = Request::post("/auth/signup")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app(state).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn valid_code_creates_company_and_admin(db: PgPool) {
    let code = invites::create_company_invite(&db, "Acme GmbH", 14)
        .await
        .unwrap();

    let (status, body) = signup(
        &db,
        false,
        json!({ "invite_code": code, "email": "Anna@Acme.de", "name": "Anna" }),
    )
    .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["role"], "admin");
    assert_eq!(body["email"], "anna@acme.de");

    let (company, sub, used): (String, Option<String>, bool) = sqlx::query_as(
        "SELECT c.name, r.cognito_sub, i.used_at IS NOT NULL
         FROM org.recruiters r
         JOIN org.companies c ON c.id = r.company_id
         JOIN org.invite_codes i ON i.used_by = r.id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(company, "Acme GmbH");
    assert!(sub.unwrap().starts_with("sub-"));
    assert!(used);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_code_works_only_once(db: PgPool) {
    let code = invites::create_company_invite(&db, "Acme GmbH", 14)
        .await
        .unwrap();
    let first = json!({ "invite_code": code, "email": "anna@acme.de", "name": "Anna" });
    let second = json!({ "invite_code": code, "email": "ben@acme.de", "name": "Ben" });

    assert_eq!(signup(&db, false, first).await.0, StatusCode::CREATED);
    let (status, body) = signup(&db, false, second).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "invalid or expired invite code");
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn unknown_code_is_rejected(db: PgPool) {
    let body = json!({ "invite_code": "inv_nope", "email": "anna@acme.de", "name": "Anna" });
    assert_eq!(signup(&db, false, body).await.0, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn same_email_twice_is_a_conflict(db: PgPool) {
    let first = invites::create_company_invite(&db, "Acme GmbH", 14)
        .await
        .unwrap();
    let second = invites::create_company_invite(&db, "Other AG", 14)
        .await
        .unwrap();

    let body = |code: &str| json!({ "invite_code": code, "email": "anna@acme.de", "name": "Anna" });
    assert_eq!(
        signup(&db, false, body(&first)).await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        signup(&db, false, body(&second)).await.0,
        StatusCode::CONFLICT
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn cognito_failure_stores_nothing(db: PgPool) {
    let code = invites::create_company_invite(&db, "Acme GmbH", 14)
        .await
        .unwrap();
    let body = json!({ "invite_code": code, "email": "anna@acme.de", "name": "Anna" });

    let (status, response) = signup(&db, true, body).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response["error"], "internal error");

    let (companies, recruiters, unused): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM org.companies),
                (SELECT count(*) FROM org.recruiters),
                (SELECT count(*) FROM org.invite_codes WHERE used_at IS NULL)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((companies, recruiters, unused), (0, 0, 1));
}
