use anyhow::{Context, Result};
use std::sync::Arc;

use core_api::{
    ai::{BedrockGenerator, DisabledGenerator, QuestionGenerator},
    app,
    config::Config,
    idp::{CognitoIdp, DisabledIdp, IdentityProvider},
    invites,
    jwt::JwtVerifier,
    AppState,
};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tracing_subscriber::{fmt, EnvFilter};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    // `core-api` alone starts the server; `core-api <command> ...` runs a one-off task.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(config.db_max_connections)
        .acquire_timeout(config.db_acquire_timeout)
        .connect(&config.database_url)
        .await
        .context("could not connect to the database")?;

    if config.run_migrations {
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .context("database migrations failed")?;
        tracing::info!("database migrations applied");
    }

    if let Some(command) = args.first() {
        return run_command(command, &args[1..], &db).await;
    }

    tracing::info!(listen_addr = %config.listen_addr, "starting core-api");

    let listener = tokio::net::TcpListener::bind(config.listen_addr)
        .await
        .with_context(|| format!("could not bind {}", config.listen_addr))?;

    let idp: Arc<dyn IdentityProvider> = match &config.cognito_user_pool_id {
        Some(pool_id) => Arc::new(CognitoIdp::new(pool_id.clone()).await),
        None => {
            tracing::warn!("COGNITO_USER_POOL_ID not set: signup is disabled");
            Arc::new(DisabledIdp)
        }
    };

    let jwt = match (&config.cognito_issuer, &config.cognito_client_id) {
        (Some(issuer), Some(client_id)) => Some(Arc::new(JwtVerifier::for_cognito(
            issuer.clone(),
            client_id.clone(),
        ))),
        _ => {
            tracing::warn!("COGNITO_ISSUER or COGNITO_CLIENT_ID not set: login is disabled");
            None
        }
    };

    let generator: Arc<dyn QuestionGenerator> = match &config.bedrock_model_id {
        Some(model_id) => Arc::new(BedrockGenerator::new(model_id.clone()).await),
        None => {
            tracing::warn!("BEDROCK_MODEL_ID not set: question generation is disabled");
            Arc::new(DisabledGenerator)
        }
    };

    let state = AppState {
        db: db.clone(),
        idp,
        jwt,
        generator,
    };
    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    db.close().await;
    tracing::info!("core-api stopped");
    Ok(())
}

/// One-off operator tasks, run inside the container, e.g.
///   docker compose exec core-api /usr/local/bin/core-api create-invite --company "Acme GmbH"
async fn run_command(command: &str, args: &[String], db: &PgPool) -> Result<()> {
    match command {
        "create-invite" => {
            let company = flag(args, "--company")
                .context("usage: core-api create-invite --company <name> [--days <1-90>]")?;
            let days = flag(args, "--days")
                .unwrap_or("14")
                .parse()
                .context("--days must be a number")?;
            let code = invites::create_company_invite(db, company, days).await?;
            tracing::info!(company, days, "invite code created");
            println!("{code}");
            Ok(())
        }
        other => anyhow::bail!("unknown command '{other}' (known: create-invite)"),
    }
}

/// The value after a flag: `--company "Acme GmbH"` gives `Acme GmbH`.
fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let position = args.iter().position(|arg| arg == name)?;
    args.get(position + 1).map(String::as_str)
}

/// JSON logs, one line per event. Level from RUST_LOG (default: info).
fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    fmt()
        .json()
        .with_env_filter(filter)
        .with_current_span(false)
        .init();
}

/// Waits for Ctrl+C or SIGTERM. Kubernetes sends SIGTERM before stopping a pod;
/// axum then finishes in-flight requests before the process exits.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to listen for Ctrl+C");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to listen for SIGTERM")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
