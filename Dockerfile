FROM rust:1.88-slim-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY src ./src

RUN cargo build --release \
    && strip /app/target/release/homework-explainer-backend \
    && libgcc_path="$(find /usr/lib /lib -name libgcc_s.so.1 | head -n 1)" \
    && mkdir -p "/runtime-libs$(dirname "$libgcc_path")" \
    && cp "$libgcc_path" "/runtime-libs$libgcc_path"

FROM gcr.io/distroless/base-nossl-debian12:nonroot

WORKDIR /app

COPY --from=builder /app/target/release/homework-explainer-backend /app/homework-explainer-backend
COPY --from=builder /runtime-libs/ /

ENV HOST=0.0.0.0
ENV PORT=8080
ENV RUST_LOG=info

EXPOSE 8080

ENTRYPOINT ["/app/homework-explainer-backend"]
