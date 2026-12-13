FROM rust:1.86-slim AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/pitchseal /usr/local/bin/pitchseal
COPY web ./web
ENV PORT=8080
ENV PITCHSEAL_DB=/data/pitchseal.db
ENV PITCHSEAL_WEB=/app/web
VOLUME ["/data"]
EXPOSE 8080
CMD ["pitchseal"]
