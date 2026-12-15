//! Helpers shared by the integration tests: a signed login token, an app state
//! that accepts it, recruiters in the database, and one request function.
//! (Each file in tests/ is its own crate; `mod common;` pulls this in.)

#![allow(dead_code)] // not every test file uses every helper

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    body::{to_bytes, Body},
    http::{header, Method, Request, StatusCode},
};
use core_api::{
    ai::{DisabledGenerator, QuestionGenerator},
    app,
    idp::DisabledIdp,
    jwt::JwtVerifier,
    AppState,
};
use jsonwebtoken::{encode, jwk::JwkSet, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub const ISSUER: &str = "https://cognito-idp.eu-central-1.amazonaws.com/eu-central-1_TEST";
pub const CLIENT_ID: &str = "test-client";
const TEST_KEY: &str = include_str!("../fixtures/jwt-test-key.pem");
const TEST_JWKS: &str = include_str!("../fixtures/jwt-test-jwks.json");

/// A valid access token for `sub`, signed with the test key.
pub fn token(sub: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let claims = json!({
        "sub": sub, "iss": ISSUER, "client_id": CLIENT_ID,
        "token_use": "access", "iat": now, "exp": now + 3600,
    });
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("test-key".into());
    encode(
        &header,
        &claims,
        &EncodingKey::from_rsa_pem(TEST_KEY.as_bytes()).unwrap(),
    )
    .unwrap()
}

/// App state whose verifier trusts the test key; no AI.
pub fn state(db: PgPool) -> AppState {
    state_with_generator(db, Arc::new(DisabledGenerator))
}

/// The same, with a question generator (usually a fake).
pub fn state_with_generator(db: PgPool, generator: Arc<dyn QuestionGenerator>) -> AppState {
    let jwks: JwkSet = serde_json::from_str(TEST_JWKS).unwrap();
    AppState {
        db,
        idp: Arc::new(DisabledIdp),
        jwt: Some(Arc::new(
            JwtVerifier::with_keys(ISSUER.into(), CLIENT_ID.into(), &jwks).unwrap(),
        )),
        generator,
    }
}

/// Creates a company with one admin recruiter; returns a login token for them.
pub async fn recruiter_in_new_company(db: &PgPool, company: &str) -> String {
    let sub = format!("sub-{}", Uuid::new_v4());
    sqlx::query(
        "WITH c AS (INSERT INTO org.companies (name) VALUES ($1) RETURNING id)
         INSERT INTO org.recruiters (company_id, cognito_sub, email, name, role)
         SELECT id, $2, $2 || '@example.com', 'Test', 'admin' FROM c",
    )
    .bind(company)
    .bind(&sub)
    .execute(db)
    .await
    .unwrap();
    token(&sub)
}

/// Sends one request to the app; returns status and JSON body (Null if empty).
pub async fn send(
    db: &PgPool,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    send_to(state(db.clone()), method, path, token, body).await
}

/// The same, against a given app state.
pub async fn send_to(
    state: AppState,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match body {
        Some(json) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app(state)
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
