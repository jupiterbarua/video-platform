//! Question generation with a fake AI, against a real PostgreSQL. Generation runs
//! in the background, so the tests poll the questions endpoint like a client would.

mod common;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use axum::http::{Method, StatusCode};
use common::{recruiter_in_new_company, send_to, state, state_with_generator};
use core_api::{
    ai::{GeneratedQuestion, GenerationError, GenerationRequest, QuestionGenerator},
    AppState,
};
use serde_json::{json, Value};
use sqlx::PgPool;

/// Answers instantly with `count` numbered questions, or fails like a throttled model.
struct FakeGenerator {
    fail: bool,
}

#[async_trait]
impl QuestionGenerator for FakeGenerator {
    async fn generate(
        &self,
        request: &GenerationRequest,
    ) -> Result<Vec<GeneratedQuestion>, GenerationError> {
        if self.fail {
            return Err(GenerationError::Throttled);
        }
        Ok((1..=request.count)
            .map(|n| GeneratedQuestion {
                text: format!("Frage {n} zu {}", request.title),
                question_type: "technical".into(),
                answer_time_seconds: 90,
                good_answer_notes: "Klare Struktur".into(),
            })
            .collect())
    }
}

fn ai(db: &PgPool, fail: bool) -> AppState {
    state_with_generator(db.clone(), Arc::new(FakeGenerator { fail }))
}

/// Creates a job with `count` questions requested; returns its ID.
async fn job(app: AppState, token: &str, count: i32) -> String {
    let body = json!({
        "title": "Rust Dev", "description": "Axum and PostgreSQL.",
        "language": "de", "seniority": "senior", "question_count": count
    });
    let (status, job) = send_to(app, Method::POST, "/jobs", Some(token), Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    job["id"].as_str().unwrap().to_string()
}

/// Polls until generation has finished, like a client would (max 5 s).
async fn wait_for_questions(app: AppState, token: &str, job_id: &str) -> Value {
    let path = format!("/jobs/{job_id}/questions");
    for _ in 0..50 {
        let (status, body) = send_to(app.clone(), Method::GET, &path, Some(token), None).await;
        assert_eq!(status, StatusCode::OK);
        if body["status"] != "generating" {
            return body;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("generation did not finish");
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn generate_then_list_questions(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;
    let job_id = job(ai(&db, false), &anna, 4).await;

    let path = format!("/jobs/{job_id}/generate-questions");
    let (status, body) = send_to(ai(&db, false), Method::POST, &path, Some(&anna), None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body["status"], "generating");

    let result = wait_for_questions(ai(&db, false), &anna, &job_id).await;
    assert_eq!(result["status"], "questions_ready");
    let questions = result["questions"].as_array().unwrap();
    assert_eq!(questions.len(), 4);
    assert_eq!(questions[0]["position"], 1);
    assert_eq!(questions[3]["text"], "Frage 4 zu Rust Dev");
    assert_eq!(questions[0]["status"], "draft");
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn generating_again_replaces_the_questions(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;
    let job_id = job(ai(&db, false), &anna, 3).await;
    let path = format!("/jobs/{job_id}/generate-questions");

    send_to(ai(&db, false), Method::POST, &path, Some(&anna), None).await;
    let first = wait_for_questions(ai(&db, false), &anna, &job_id).await;
    send_to(ai(&db, false), Method::POST, &path, Some(&anna), None).await;
    let second = wait_for_questions(ai(&db, false), &anna, &job_id).await;

    assert_eq!(second["questions"].as_array().unwrap().len(), 3);
    assert_ne!(first["questions"][0]["id"], second["questions"][0]["id"]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_failed_generation_is_reported(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;
    let job_id = job(ai(&db, true), &anna, 3).await;

    let path = format!("/jobs/{job_id}/generate-questions");
    assert_eq!(
        send_to(ai(&db, true), Method::POST, &path, Some(&anna), None)
            .await
            .0,
        StatusCode::ACCEPTED
    );

    let result = wait_for_questions(ai(&db, true), &anna, &job_id).await;
    assert_eq!(result["status"], "generation_failed");
    assert!(result["generation_error"]
        .as_str()
        .unwrap()
        .contains("quota"));
    assert_eq!(result["questions"].as_array().unwrap().len(), 0);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn another_company_can_neither_generate_nor_read(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;
    let olaf = recruiter_in_new_company(&db, "Other AG").await;
    let job_id = job(ai(&db, false), &anna, 3).await;

    let generate = format!("/jobs/{job_id}/generate-questions");
    let read = format!("/jobs/{job_id}/questions");
    assert_eq!(
        send_to(ai(&db, false), Method::POST, &generate, Some(&olaf), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send_to(ai(&db, false), Method::GET, &read, Some(&olaf), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn without_a_model_generation_is_503(db: PgPool) {
    let anna = recruiter_in_new_company(&db, "Acme GmbH").await;
    let job_id = job(state(db.clone()), &anna, 3).await;

    let path = format!("/jobs/{job_id}/generate-questions");
    let (status, body) = send_to(state(db.clone()), Method::POST, &path, Some(&anna), None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        body["error"],
        "question generation is not configured (no model)"
    );
}
