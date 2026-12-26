ARG RUST_IMAGE=rust:1.100.1-bookworm
FROM ${RUST_IMAGE} AS builder
ARG SHOWRUNNER_REVISION
ARG SHOWRUNNER_DIRTY
WORKDIR /src
COPY . .
ARG CARGO_FEATURES=""
RUN cargo build --locked --release --features "$CARGO_FEATURES"
FROM debian:bookworm-slim
COPY --from=builder /src/target/release/showrunner /usr/local/bin/
WORKDIR /project
USER 65534:65534
ENTRYPOINT ["showrunner"]
