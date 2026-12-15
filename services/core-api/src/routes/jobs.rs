//! Jobs: `POST /jobs`, `GET /jobs`, `GET /jobs/{id}`.
//!
//! Tenant isolation: every query filters by the logged-in recruiter's company,
//! taken from `CurrentRecruiter` (our database), never from the request. A job of
//! another company answers 404, exactly like a job that doesn't exist.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{auth::CurrentRecruiter, error::ApiError, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/jobs", get(list_jobs).post(create_job))
        .route("/jobs/{id}", get(get_job))
}

#[derive(Debug, Deserialize)]
pub struct CreateJob {
    pub title: String,
    pub description: String,
    /// Interview language, e.g. "de", "en" or "pt-BR".
    pub language: String,
    pub seniority: String,
    pub question_count: i32,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Job {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub language: String,
    pub seniority: String,
    pub question_count: i32,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

async fn create_job(
    State(state): State<AppState>,
    recruiter: CurrentRecruiter,
    Json(request): Json<CreateJob>,
) -> Result<(StatusCode, Json<Job>), ApiError> {
    let request = validate(request)?;

    let job: Job = sqlx::query_as(
        "INSERT INTO jobs.jobs
             (company_id, created_by, title, description, language, seniority, question_count)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id, title, description, language, seniority, question_count, status, created_at",
    )
    .bind(recruiter.company_id)
    .bind(recruiter.id)
    .bind(&request.title)
    .bind(&request.description)
    .bind(&request.language)
    .bind(&request.seniority)
    .bind(request.question_count)
    .fetch_one(&state.db)
    .await?;

    tracing::info!(job_id = %job.id, company_id = %recruiter.company_id, "job created");
    Ok((StatusCode::CREATED, Json(job)))
}

async fn list_jobs(
    State(state): State<AppState>,
    recruiter: CurrentRecruiter,
) -> Result<Json<Vec<Job>>, ApiError> {
    let jobs = sqlx::query_as(
        "SELECT id, title, description, language, seniority, question_count, status, created_at
         FROM jobs.jobs
         WHERE company_id = $1
         ORDER BY created_at DESC
         LIMIT 100",
    )
    .bind(recruiter.company_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(jobs))
}

async fn get_job(
    State(state): State<AppState>,
    recruiter: CurrentRecruiter,
    Path(id): Path<Uuid>,
) -> Result<Json<Job>, ApiError> {
    sqlx::query_as(
        "SELECT id, title, description, language, seniority, question_count, status, created_at
         FROM jobs.jobs
         WHERE id = $1 AND company_id = $2",
    )
    .bind(id)
    .bind(recruiter.company_id)
    .fetch_optional(&state.db)
    .await?
    .map(Json)
    .ok_or_else(|| ApiError::NotFound("job not found".into()))
}

/// Trims text and checks every field; the database CHECKs are the second line of defence.
fn validate(mut job: CreateJob) -> Result<CreateJob, ApiError> {
    job.title = job.title.trim().to_string();
    job.description = job.description.trim().to_string();
    job.language = job.language.trim().to_string();

    let bad = |message: &str| Err(ApiError::BadRequest(message.into()));
    if job.title.is_empty() || job.title.chars().count() > 200 {
        return bad("title must be 1 to 200 characters");
    }
    if job.description.is_empty() || job.description.chars().count() > 20_000 {
        return bad("description must be 1 to 20000 characters");
    }
    if !is_language_tag(&job.language) {
        return bad("language must be a code like \"de\", \"en\" or \"pt-BR\"");
    }
    if !["junior", "mid", "senior", "lead"].contains(&job.seniority.as_str()) {
        return bad("seniority must be junior, mid, senior or lead");
    }
    // if !(1..=20).contains(&job.question_count) {
    //     return bad("question_count must be between 1 and 20");
    // }
    if !(3..=10).contains(&job.question_count) {
        return bad("question_count must be between 3 and 10");
    }
    Ok(job)
}

/// "de", "en", or a language with a region: "pt-BR".
fn is_language_tag(tag: &str) -> bool {
    let (language, region) = match tag.split_once('-') {
        Some((language, region)) => (language, Some(region)),
        None => (tag, None),
    };
    language.len() == 2
        && language.chars().all(|c| c.is_ascii_lowercase())
        && region.is_none_or(|r| r.len() == 2 && r.chars().all(|c| c.is_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job() -> CreateJob {
        CreateJob {
            title: "  Senior Rust Developer ".into(),
            description: "Build our video platform.".into(),
            language: "de".into(),
            seniority: "senior".into(),
            question_count: 8,
        }
    }

    #[test]
    fn a_valid_job_is_trimmed_and_accepted() {
        assert_eq!(validate(job()).unwrap().title, "Senior Rust Developer");
    }

    #[test]
    fn question_count_boundaries() {
        for (count, ok) in [(2, false), (3, true), (10, true), (11, false)] {
            let mut j = job();
            j.question_count = count;
            assert_eq!(validate(j).is_ok(), ok, "question_count {count}");
        }
    }

    #[test]
    fn invalid_fields_are_rejected() {
        let cases: [fn(&mut CreateJob); 5] = [
            |j| j.title = " ".into(),
            |j| j.description = String::new(),
            |j| j.language = "german".into(),
            |j| j.seniority = "guru".into(),
            |j| j.question_count = 50,
        ];
        for change in cases {
            let mut j = job();
            change(&mut j);
            assert!(validate(j).is_err());
        }
    }

    #[test]
    fn language_tags() {
        for ok in ["de", "en", "pt-BR"] {
            assert!(is_language_tag(ok), "{ok}");
        }
        for bad in ["", "DE", "deu", "pt-br", "pt_BR", "pt-BRA"] {
            assert!(!is_language_tag(bad), "{bad}");
        }
    }
}
