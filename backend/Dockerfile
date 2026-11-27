# ---- build stage: the Rust toolchain never ships to production ----
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release

# ---- runtime stage: slim debian, non-root, curl for the compose healthcheck ----
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/note-backend /usr/local/bin/note-backend
# Data (SQLite database + uploaded images) is a bind mount in production; create
# the mount point owned by the runtime user so a fresh volume works without chown.
RUN mkdir -p /data && chown 65534:65534 /data
WORKDIR /app
ENV PORT=8080 NOTE_DATA_DIR=/data
EXPOSE 8080
USER 65534:65534
ENTRYPOINT ["/usr/local/bin/note-backend"]
