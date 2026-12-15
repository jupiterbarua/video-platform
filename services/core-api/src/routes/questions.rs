//! `POST /jobs/{id}/generate-questions` starts AI generation in the background and
//! answers 202 at once; `GET /jobs/{id}/questions` shows the status and the result.
//!
//! The model call takes seconds, longer than an HTTP request should wait. The job's
//! status tells the client where generation is: generating → questions_ready or
//! generation_failed. Generating again replaces the job's questions.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    ai::{GeneratedQuestion, GenerationError, GenerationRequest},
    auth::CurrentRecruiter,
    error::ApiError,
    AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/generate-questions", post(start_generation))
        .route("/jobs/{id}/questions", get(list_questions))
}

#[derive(sqlx::FromRow)]
struct JobForGeneration {
    title: String,
    description: String,
    language: String,
    seniority: String,
    question_count: i32,
    status: String,
}

async fn start_generation(
    State(state): State<AppState>,
    recruiter: CurrentRecruiter,
    Path(job_id): Path<Uuid>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if !state.generator.is_configured() {
        return Err(ApiError::Unavailable(
            GenerationError::NotConfigured.to_string(),
        ));
    }

    let mut tx = state.db.begin().await?;
    let job: JobForGeneration = sqlx::query_as(
        "SELECT title, description, language, seniority, question_count, status
         FROM jobs.jobs WHERE id = $1 AND company_id = $2
         FOR UPDATE",
    )
    .bind(job_id)
    .bind(recruiter.company_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::NotFound("job not found".into()))?;

    if job.status == "generating" {
        return Err(ApiError::Conflict(
            "questions are already being generated".into(),
        ));
    }
    sqlx::query(
        "UPDATE jobs.jobs SET status = 'generating', generation_error = NULL WHERE id = $1",
    )
    .bind(job_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    let request = GenerationRequest {
        title: job.title,
        description: job.description,
        language: job.language,
        seniority: job.seniority,
        count: usize::try_from(job.question_count).unwrap_or(1),
    };
    // Runs after this response is sent. It owns clones of what it needs.
    tokio::spawn(generate_and_store(
        state,
        recruiter.company_id,
        job_id,
        request,
    ));

    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "job_id": job_id, "status": "generating" })),
    ))
}

/// The background part: call the model, then store the questions or the failure.
async fn generate_and_store(
    state: AppState,
    company_id: Uuid,
    job_id: Uuid,
    request: GenerationRequest,
) {
    let started = std::time::Instant::now();
    let result = match state.generator.generate(&request).await {
        Ok(questions) => store_questions(&state, company_id, job_id, &questions).await,
        Err(error) => Err(error.into()),
    };

    match result {
        Ok(()) => {
            tracing::info!(%job_id, ms = started.elapsed().as_millis(), "questions generated")
        }
        Err(error) => {
            tracing::warn!(%job_id, error = format!("{error:#}"), "question generation failed");
            let message = match error.downcast_ref::<GenerationError>() {
                Some(generation) => generation.to_string(),
                None => "internal error".to_string(),
            };
            let marked = sqlx::query(
                "UPDATE jobs.jobs SET status = 'generation_failed', generation_error = $2 WHERE id = $1",
            )
            .bind(job_id)
            .bind(message)
            .execute(&state.db)
            .await;
            if let Err(error) = marked {
                tracing::error!(%job_id, %error, "could not mark the job as failed");
            }
        }
    }
}

/// Replaces the job's questions and marks it ready, in one transaction.
async fn store_questions(
    state: &AppState,
    company_id: Uuid,
    job_id: Uuid,
    questions: &[GeneratedQuestion],
) -> anyhow::Result<()> {
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM jobs.questions WHERE job_id = $1")
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    for (index, question) in questions.iter().enumerate() {
        sqlx::query(
            "INSERT INTO jobs.questions
                 (job_id, company_id, position, text, question_type, answer_time_seconds, good_answer_notes)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(job_id)
        .bind(company_id)
        .bind(i32::try_from(index + 1)?)
        .bind(&question.text)
        .bind(&question.question_type)
        .bind(question.answer_time_seconds)
        .bind(&question.good_answer_notes)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE jobs.jobs SET status = 'questions_ready', generation_error = NULL WHERE id = $1",
    )
    .bind(job_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Serialize)]
pub struct QuestionsResponse {
    pub job_id: Uuid,
    pub status: String,
    pub generation_error: Option<String>,
    pub questions: Vec<Question>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Question {
    pub id: Uuid,
    pub position: i32,
    pub text: String,
    pub question_type: String,
    pub answer_time_seconds: i32,
    pub good_answer_notes: String,
    pub status: String,
}

async fn list_questions(
    State(state): State<AppState>,
    recruiter: CurrentRecruiter,
    Path(job_id): Path<Uuid>,
) -> Result<Json<QuestionsResponse>, ApiError> {
    let (status, generation_error): (String, Option<String>) = sqlx::query_as(
        "SELECT status, generation_error FROM jobs.jobs WHERE id = $1 AND company_id = $2",
    )
    .bind(job_id)
    .bind(recruiter.company_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::NotFound("job not found".into()))?;

    let questions = sqlx::query_as(
        "SELECT id, position, text, question_type, answer_time_seconds, good_answer_notes, status
         FROM jobs.questions
         WHERE job_id = $1 AND company_id = $2
         ORDER BY position",
    )
    .bind(job_id)
    .bind(recruiter.company_id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(QuestionsResponse {
        job_id,
        status,
        generation_error,
        questions,
    }))
}
