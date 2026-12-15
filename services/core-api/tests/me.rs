//! Login tokens and `GET /me`. Tokens are signed here with a test-only RSA key
//! (tests/fixtures), exactly as Cognito signs real ones, so the real verification
//! code runs: signature, expiry, issuer, token type and app client.

use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
};
use core_api::{app, idp::DisabledIdp, jwt::JwtVerifier, AppState};
use jsonwebtoken::{encode, jwk::JwkSet, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tower::ServiceExt;

const ISSUER: &str = "https://cognito-idp.eu-central-1.amazonaws.com/eu-central-1_TEST";
const CLIENT_ID: &str = "test-client";
const TEST_KEY: &str = include_str!("fixtures/jwt-test-key.pem");
const TEST_JWKS: &str = include_str!("fixtures/jwt-test-jwks.json");

fn token(sub: &str, adjust: impl FnOnce(&mut Value)) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut claims = json!({
        "sub": sub,
        "iss": ISSUER,
        "client_id": CLIENT_ID,
        "token_use": "access",
        "iat": now,
        "exp": now + 3600,
    });
    adjust(&mut claims);
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("test-key".into());
    let key = EncodingKey::from_rsa_pem(TEST_KEY.as_bytes()).unwrap();
    encode(&header, &claims, &key).unwrap()
}

fn state(db: PgPool) -> AppState {
    let jwks: JwkSet = serde_json::from_str(TEST_JWKS).unwrap();
    let verifier = JwtVerifier::with_keys(ISSUER.into(), CLIENT_ID.into(), &jwks).unwrap();
    AppState {
        db,
        idp: Arc::new(DisabledIdp),
        jwt: Some(Arc::new(verifier)),
        generator: Arc::new(core_api::ai::DisabledGenerator),
    }
}

/// A pool that never connects: for checks that fail before the database.
fn no_database() -> PgPool {
    PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(300))
        .connect_lazy("postgres://test:test@127.0.0.1:1/test")
        .unwrap()
}

async fn get_me(state: AppState, token: Option<String>) -> (StatusCode, Value) {
    let mut request = Request::get("/me");
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = app(state)
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn no_token_is_401() {
    let (status, body) = get_me(state(no_database()), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "missing bearer token");
}

#[tokio::test]
async fn bad_tokens_are_401() {
    let bad = [
        "not-a-jwt".to_string(),
        token("sub-1", |c| c["exp"] = json!(1)), // expired
        token("sub-1", |c| c["iss"] = json!("https://evil.example")), // other issuer
        token("sub-1", |c| c["client_id"] = json!("other-client")), // other app
        token("sub-1", |c| c["token_use"] = json!("id")), // ID token, not access
    ];
    for token in bad {
        let (status, _) = get_me(state(no_database()), Some(token.clone())).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "accepted: {token}");
    }
}

#[tokio::test]
async fn tampered_token_is_401() {
    let mut parts: Vec<String> = token("sub-1", |_| {})
        .split('.')
        .map(String::from)
        .collect();
    // Same signature, different payload: claims to be someone else.
    parts[1] = token("sub-2", |_| {})
        .split('.')
        .nth(1)
        .unwrap()
        .to_string();
    let (status, _) = get_me(state(no_database()), Some(parts.join("."))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn valid_token_without_recruiter_is_403(db: PgPool) {
    let (status, _) = get_me(state(db), Some(token("unknown-sub", |_| {}))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn valid_token_returns_recruiter_and_company(db: PgPool) {
    sqlx::query(
        "WITH c AS (INSERT INTO org.companies (name) VALUES ('Acme GmbH') RETURNING id)
         INSERT INTO org.recruiters (company_id, cognito_sub, email, name, role)
         SELECT id, 'sub-anna', 'anna@acme.de', 'Anna', 'admin' FROM c",
    )
    .execute(&db)
    .await
    .unwrap();

    let (status, body) = get_me(state(db), Some(token("sub-anna", |_| {}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["email"], "anna@acme.de");
    assert_eq!(body["role"], "admin");
    assert_eq!(body["company"]["name"], "Acme GmbH");
}
