# syntax=docker/dockerfile:1.7

ARG NODE_VERSION=22
ARG RUST_VERSION=1

# ------------------------------------------------------------------------------
# Stage 1: Build Frontend Assets (Inertia v3 + React 19 + Tailwind v4 + Vite Plus)
# ------------------------------------------------------------------------------
FROM node:${NODE_VERSION}-bookworm-slim AS assets

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund

COPY tsconfig.json vite.config.ts ./
COPY resources ./resources
COPY public ./public

RUN rm -f public/hot && npm run build

# ------------------------------------------------------------------------------
# Stage 2: Build Native Release Binary (Laravel for Rust 0.3 / Axum + Tokio)
# ------------------------------------------------------------------------------
FROM rust:${RUST_VERSION}-bookworm AS builder

WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        cmake \
        pkg-config \
        libssl-dev \
        libsqlite3-dev \
    && rm -rf /var/lib/apt/lists/*

# Pre-fetch crate dependencies for faster rebuilds when only application code changes
COPY Cargo.toml Cargo.lock ./
COPY .cargo ./.cargo
RUN mkdir -p src \
    && printf 'fn main() {}\n' > src/main.rs \
    && touch src/lib.rs \
    && cargo fetch --locked \
    && rm -rf src

# Copy application sources, migrations, schema snapshots, and root templates
COPY build.rs ./
COPY src ./src
COPY database ./database
COPY resources/views ./resources/views

RUN cargo build --release --locked \
    && strip target/release/iqbil-rust

# ------------------------------------------------------------------------------
# Stage 3: Minimal Production Runtime Image
# ------------------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

ENV DEBIAN_FRONTEND=noninteractive \
    TZ=Asia/Jakarta \
    APP_ENV=production \
    APP_DEBUG=false \
    APP_BASE_PATH=/app \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    LOG_CHANNEL=stderr \
    LOG_LEVEL=info

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        gosu \
        procps \
        sqlite3 \
        tzdata \
    && ln -snf /usr/share/zoneinfo/Asia/Jakarta /etc/localtime \
    && echo "Asia/Jakarta" > /etc/timezone \
    && rm -rf /var/lib/apt/lists/*

# Create dedicated non-root application user (UID/GID 1000)
RUN groupadd --gid 1000 iqbill \
    && useradd --uid 1000 --gid 1000 --home-dir /app --shell /usr/sbin/nologin iqbill

WORKDIR /app

# Copy compiled binary, static assets, Inertia root views, and container entrypoint
COPY --from=builder /app/target/release/iqbil-rust /usr/local/bin/iqbil-rust
COPY --from=assets /app/public /app/public
COPY resources/views /app/resources/views
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh

RUN sed -i 's/\r$//' /usr/local/bin/entrypoint.sh \
    && chmod +x /usr/local/bin/iqbil-rust /usr/local/bin/entrypoint.sh \
    && mkdir -p /app/storage/app /app/storage/app/backups /app/storage/logs \
    && chown -R iqbill:iqbill /app

EXPOSE 8000

HEALTHCHECK --interval=15s --timeout=5s --start-period=20s --retries=5 \
    CMD curl -fsS http://127.0.0.1:8000/up >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
