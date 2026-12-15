//! Jobs against a real PostgreSQL, with two companies to prove tenant isolation.

mod common;

use axum::http::{Method, StatusCode};
use common::{recruiter_in_new_company, send};
use serde_json::{json, Value};
use sqlx::PgPool;

fn new_job(title: &str) -> Value {
    json!({
        "title": title,
        "description": "Build and run our Rust video platform on AWS.",
        "language": "de",
        "seniority": "senior",
        "question_count": 8
    })
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn create_then_read_a_job(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;

    let (status, created) = send(
        &db,
        Method::POST,
        "/jobs",
        Some(&anna),
        Some(new_job("Rust Dev")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["status"], "draft");

    let path = format!("/jobs/{}", created["id"].as_str().unwrap());
    let (status, read) = send(&db, Method::GET, &path, Some(&anna), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(read["title"], "Rust Dev");
    assert_eq!(read["question_count"], 8);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn another_company_sees_nothing(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;
    let olaf = recruiter_in_new_company(&db, "Other AG").await;

    let (_, job) = send(
        &db,
        Method::POST,
        "/jobs",
        Some(&anna),
        Some(new_job("Rust Dev")),
    )
    .await;
    let path = format!("/jobs/{}", job["id"].as_str().unwrap());

    // Olaf can't read Anna's job: 404, as if it didn't exist (no hint that it does).
    let (status, _) = send(&db, Method::GET, &path, Some(&olaf), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // And his list is empty, while Anna's has her job.
    let (_, olafs) = send(&db, Method::GET, "/jobs", Some(&olaf), None).await;
    let (_, annas) = send(&db, Method::GET, "/jobs", Some(&anna), None).await;
    assert_eq!(olafs.as_array().unwrap().len(), 0);
    assert_eq!(annas.as_array().unwrap().len(), 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn list_is_newest_first(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;
    for title in ["First", "Second"] {
        send(
            &db,
            Method::POST,
            "/jobs",
            Some(&anna),
            Some(new_job(title)),
        )
        .await;
    }
    let (_, jobs) = send(&db, Method::GET, "/jobs", Some(&anna), None).await;
    let titles: Vec<&str> = jobs
        .as_array()
        .unwrap()
        .iter()
        .map(|j| j["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Second", "First"]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn invalid_job_is_400_and_unknown_id_is_404(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;

    let mut bad = new_job("Rust Dev");
    bad["question_count"] = json!(99);
    let (status, body) = send(&db, Method::POST, "/jobs", Some(&anna), Some(bad)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "question_count must be between 3 and 10");

    let path = format!("/jobs/{}", uuid::Uuid::new_v4());
    assert_eq!(
        send(&db, Method::GET, &path, Some(&anna), None).await.0,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn jobs_need_a_login(db: PgPool) {
    let (status, _) = send(&db, Method::GET, "/jobs", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
// #[test]
// fn question_count_boundaries() {
//     for (count, ok) in [(2, false), (3, true), (10, true), (11, false)] {
//         let mut j = job();
//         j.question_count = count;
//         assert_eq!(validate(j).is_ok(), ok, "question_count {count}");
//     }
// }
