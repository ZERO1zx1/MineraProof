# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS builder
WORKDIR /app

# Compile third-party dependencies first so source changes do not invalidate the
# expensive layer. The dummy target is replaced by the real tree below.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo build --release \
    && rm -rf src

COPY src ./src
COPY migrations ./migrations
RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 mineraproof \
    && useradd --system --uid 10001 --gid mineraproof --home-dir /app --shell /usr/sbin/nologin mineraproof

WORKDIR /app
COPY --from=builder /app/target/release/mineraproof-backend /usr/local/bin/mineraproof-backend
COPY --from=builder /app/migrations /app/migrations

ENV APP_ENV=production \
    RUST_LOG=info,mineraproof_backend=info

USER mineraproof
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS --insecure https://127.0.0.1:8080/api/v1/health 2>/dev/null \
        || curl -fsS http://127.0.0.1:8080/api/v1/health \
        || exit 1

CMD ["mineraproof-backend"]
