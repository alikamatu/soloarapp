# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.loc* build.rs ./
COPY migrations ./migrations
COPY src ./src

RUN cargo build --release --bins

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --create-home --shell /usr/sbin/nologin appuser \
    && mkdir -p /var/lib/verizon-auction/storage \
    && chown -R appuser:appuser /var/lib/verizon-auction

WORKDIR /app

COPY --from=builder /app/target/release/auction-backend /usr/local/bin/auction-backend
COPY --from=builder /app/target/release/auction-worker /usr/local/bin/auction-worker
COPY --from=builder /app/target/release/bootstrap-admin /usr/local/bin/bootstrap-admin
COPY --from=builder /app/migrations /app/migrations

ENV APP_HOST=0.0.0.0 \
    APP_PORT=8080

USER appuser

EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/health || exit 1

CMD ["auction-backend"]
