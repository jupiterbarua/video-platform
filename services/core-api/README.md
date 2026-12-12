# core-api

The M1 REST service: organizations, questions and interviews (ADR 0008). This is the
skeleton: health endpoints, configuration, logging, migrations, Docker and CI.

## Run locally

With Docker (PostgreSQL included):

```bash
docker compose up --build          # from the repository root
curl localhost:8080/healthz        # {"status":"ok"}
curl localhost:8080/readyz         # {"database":"ok","status":"ready"}
```

Without Docker for the service (faster while coding):

```bash
docker compose up -d postgres
DATABASE_URL=postgres://vip:vip-local@localhost:5432/video_platform cargo run -p core-api
```

## Test and check

```bash
cargo test                                  # unit + HTTP tests, no database needed
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

## Endpoints

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/healthz` | Liveness: the process runs. Never checks the database |
| GET | `/readyz` | Readiness: the database answers `SELECT 1`; 503 otherwise |

## Configuration (environment variables)

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | – (required) | PostgreSQL connection string |
| `PORT` | `8080` | HTTP port |
| `DB_MAX_CONNECTIONS` | `10` | Connection pool size |
| `DB_ACQUIRE_TIMEOUT_SECS` | `3` | Wait for a free connection |
| `RUN_MIGRATIONS` | `true` | Apply pending migrations on startup |
| `RUST_LOG` | `info` | Log level, e.g. `info,core_api=debug` |

Logs are JSON, one line per event. On SIGTERM (what Kubernetes sends before stopping a
pod) the server finishes in-flight requests and closes the database pool.

## Database

Migrations live in `migrations/` and run on startup (sqlx). The Organization module owns
the `org` schema (one schema per module).

## Images

- Pull requests: `ci.yml` checks formatting, clippy and tests, and builds the image.
- Merge to `main`: `build.yml` builds an arm64 image and pushes it to ECR
  `video-platform/core-api:<git-sha>` using the `github-build` role (OIDC, no keys).
