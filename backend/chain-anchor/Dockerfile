FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY backend ./backend
RUN --mount=type=secret,id=custom_ca,required=false \
    if [ -s /run/secrets/custom_ca ]; then \
      cat /etc/ssl/certs/ca-certificates.crt /run/secrets/custom_ca > /tmp/ca-bundle.crt; \
      export CARGO_HTTP_CAINFO=/tmp/ca-bundle.crt SSL_CERT_FILE=/tmp/ca-bundle.crt; \
    fi && \
    cargo build --release -p mineraproof-chain-anchor --bin mineraproof-chain-anchor

FROM debian:bookworm-slim
RUN useradd --system --uid 10002 anchor
COPY --from=build /src/target/release/mineraproof-chain-anchor /usr/local/bin/mineraproof-chain-anchor
USER anchor
ENTRYPOINT ["mineraproof-chain-anchor"]
