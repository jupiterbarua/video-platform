# syntax=docker/dockerfile:1
# Build context: the repository root (Cargo workspace).
#   docker build -f services/core-api/Dockerfile -t core-api .
#
# cargo-chef caches dependency builds: when only our code changes, the
# dependencies layer is reused and rebuilds take seconds instead of minutes.

FROM rust:1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

# 1. Work out which dependencies are needed (the "recipe").
FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY services ./services
COPY crates ./crates
RUN cargo chef prepare --recipe-path recipe.json

# 2. Build only the dependencies (cached layer), then our code.
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json --bin core-api
COPY Cargo.toml Cargo.lock ./
COPY services ./services
COPY crates ./crates
RUN cargo build --release --locked --bin core-api

# 3. Small runtime image: no shell, no package manager, runs as non-root.
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
COPY --from=builder /app/target/release/core-api /usr/local/bin/core-api
ENV PORT=8080
EXPOSE 8080
USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/core-api"]
