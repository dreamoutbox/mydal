# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked --bin mydal-web

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 1000 mydal \
    && useradd --uid 1000 --gid 1000 --create-home --shell /usr/sbin/nologin mydal \
    && mkdir -p /config \
    && chown mydal:mydal /config

COPY --from=builder /app/target/release/mydal-web /usr/local/bin/mydal-web

USER mydal
WORKDIR /config

ENV MYDAL_CONFIG_DIR=/config \
    MYDAL_WEB_LISTEN=0.0.0.0:3000 \
    RUST_LOG=mydal_web=info,mydal_core=info

VOLUME ["/config"]
EXPOSE 3000

HEALTHCHECK --interval=10s --timeout=3s --start-period=5s --retries=3 \
    CMD ["curl", "-sf", "http://127.0.0.1:3000/healthz"]

ENTRYPOINT ["/usr/local/bin/mydal-web"]
