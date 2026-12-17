# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# The server embeds the dashboard at compile time, so web/ must be in the context.
COPY web ./web
RUN cargo build --release --locked -p phtt-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl sqlite3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /data phtt \
    && mkdir /data \
    && chown phtt:phtt /data
COPY --from=build /src/target/release/phtt-server /usr/local/bin/phtt-server
ENV DATABASE_PATH=/data/phtt.db \
    BIND=0.0.0.0:8787
USER phtt
VOLUME /data
EXPOSE 8787
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8787/healthz || exit 1
CMD ["phtt-server"]
