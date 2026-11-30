FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY backend ./backend
RUN --mount=type=secret,id=custom_ca,required=false \
    --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,sharing=locked \
    if [ -s /run/secrets/custom_ca ]; then \
      cat /etc/ssl/certs/ca-certificates.crt /run/secrets/custom_ca > /tmp/ca-bundle.crt; \
      export CARGO_HTTP_CAINFO=/tmp/ca-bundle.crt SSL_CERT_FILE=/tmp/ca-bundle.crt; \
    fi && \
    cargo build --locked --release -p mineraproof-api-gateway && \
    install -Dm755 target/release/mineraproof-api-gateway /output/mineraproof-api-gateway

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 mineraproof
COPY --from=build /output/mineraproof-api-gateway /usr/local/bin/mineraproof-api-gateway
USER mineraproof
EXPOSE 8080
ENTRYPOINT ["mineraproof-api-gateway"]

