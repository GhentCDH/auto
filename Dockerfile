# Stage 1: Build frontend
FROM oven/bun:1 AS frontend-builder

WORKDIR /app/frontend

# Copy package files first for better layer caching
COPY frontend/package.json frontend/bun.lock* ./

# Install dependencies
RUN bun install --frozen-lockfile

# Copy frontend source (node_modules ignored in .dockerignore)
COPY frontend/ .

# Build frontend (outputs to ../frontend-dist/)
RUN bun run build

# Stage 2: Build Rust backend

FROM lukemathwalker/cargo-chef:0.1.77-rust-1.96-alpine3.23 AS chef

WORKDIR /app

FROM chef AS planner

# Workspace root resolves every member manifest, even though we only build the
# `auto` package. Copy auto-cli so cargo can parse the workspace graph.
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY auto-cli ./auto-cli

RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
RUN apk add --no-cache musl-dev openssl-dev openssl-libs-static pkgconfig curl

COPY --from=planner /app/recipe.json .
# -p auto: cook only the auto package's deps, skip auto-cli's.
RUN cargo chef cook --release -p auto

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY auto-cli ./auto-cli
COPY migrations ./migrations
COPY --from=frontend-builder /app/frontend-dist /app/frontend-dist

RUN SKIP_FRONTEND_BUILD=1 cargo build --release -p auto
RUN mv target/release/auto-server app

FROM alpine:3.23 AS runtime

RUN apk add --no-cache tini ca-certificates

WORKDIR /app
COPY --from=builder /app/app /usr/local/bin/
# Image scanning: static Go binaries, copied from the official images.
COPY --from=docker.io/anchore/syft:v1.57.2 /syft /usr/local/bin/syft
COPY --from=docker.io/anchore/grype:v0.122.1 /grype /usr/local/bin/grype

ENTRYPOINT ["/sbin/tini", "--", "/usr/local/bin/app"]
