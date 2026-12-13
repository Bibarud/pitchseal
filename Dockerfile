FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates curl && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/pitchseal /app/pitchseal
COPY web /app/web
ENV PITCHSEAL_HOST=0.0.0.0
ENV PORT=8080
ENV PITCHSEAL_DB=/data/pitchseal.db
ENV PITCHSEAL_WEB=/app/web
VOLUME ["/data"]
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 CMD curl -fsS http://127.0.0.1:8080/api/health || exit 1
CMD ["/app/pitchseal"]
