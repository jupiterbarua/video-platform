//! Tests that run without a database: the pool connects lazily, so /healthz works
//! and /readyz reports the database as unavailable.

use std::{sync::Arc, time::Duration};

use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use core_api::{app, idp::DisabledIdp, AppState};
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

fn state_without_database() -> AppState {
    let db = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(300))
        // Port 1 is never a PostgreSQL server, so every connection attempt fails fast.
        .connect_lazy("postgres://test:test@127.0.0.1:1/test")
        .expect("a valid connection string");
    AppState {
        db,
        idp: Arc::new(DisabledIdp),
        jwt: None,
        generator: Arc::new(core_api::ai::DisabledGenerator),
    }
}

async fn get(path: &str) -> (StatusCode, Value) {
    let response = app(state_without_database())
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn healthz_is_ok_without_a_database() {
    let (status, body) = get("/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn readyz_reports_an_unavailable_database() {
    let (status, body) = get("/readyz").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["database"], "unavailable");
}

#[tokio::test]
async fn unknown_path_is_not_found() {
    let response = app(state_without_database())
        .oneshot(Request::get("/nope").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
