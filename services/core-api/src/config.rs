//! Configuration from environment variables (12-factor): the same image runs in
//! every environment, only the variables differ.

use std::{env, net::SocketAddr, time::Duration};

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct Config {
    /// PostgreSQL connection string, e.g. postgres://user:pass@host:5432/db
    pub database_url: String,
    /// Address the HTTP server listens on.
    pub listen_addr: SocketAddr,
    /// Maximum number of pooled database connections.
    pub db_max_connections: u32,
    /// How long to wait for a free database connection.
    pub db_acquire_timeout: Duration,
    /// Run pending migrations on startup.
    pub run_migrations: bool,
    /// Cognito user pool for recruiter logins. Without it, signup answers 503.
    pub cognito_user_pool_id: Option<String>,
    /// Token issuer (the user pool's URL) and app client, for verifying logins.
    pub cognito_issuer: Option<String>,
    pub cognito_client_id: Option<String>,
    /// Bedrock model (or inference profile) ID for question generation.
    pub bedrock_model_id: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let database_url = env::var("DATABASE_URL").context("DATABASE_URL must be set")?;

        let port: u16 = optional("PORT", "8080")
            .parse()
            .context("PORT must be a number")?;

        let db_max_connections = optional("DB_MAX_CONNECTIONS", "10")
            .parse()
            .context("DB_MAX_CONNECTIONS must be a number")?;

        let db_acquire_timeout_secs: u64 = optional("DB_ACQUIRE_TIMEOUT_SECS", "3")
            .parse()
            .context("DB_ACQUIRE_TIMEOUT_SECS must be a number")?;

        let run_migrations = optional("RUN_MIGRATIONS", "true")
            .parse()
            .context("RUN_MIGRATIONS must be true or false")?;

        Ok(Self {
            database_url,
            listen_addr: SocketAddr::from(([0, 0, 0, 0], port)),
            db_max_connections,
            db_acquire_timeout: Duration::from_secs(db_acquire_timeout_secs),
            run_migrations,
            cognito_user_pool_id: maybe("COGNITO_USER_POOL_ID"),
            cognito_issuer: maybe("COGNITO_ISSUER"),
            cognito_client_id: maybe("COGNITO_CLIENT_ID"),
            bedrock_model_id: maybe("BEDROCK_MODEL_ID"),
        })
    }
}

fn optional(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

/// An environment variable that may be missing; empty counts as missing.
fn maybe(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}
