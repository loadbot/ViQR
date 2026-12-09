# ==============================================================================
# Stage 1: Build 100% Static Linux Binary (musl, LTO, stripped, zero C deps)
# ==============================================================================
FROM rust:1-alpine AS builder

RUN apk add --no-cache musl-dev

WORKDIR /app

# Cache Cargo dependencies first for fast rebuilds
COPY Cargo.toml Cargo.lock* ./
RUN mkdir src \
    && echo "fn main() {}" > src/main.rs \
    && RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-unknown-linux-musl \
    && rm -rf src

# Copy actual application source & force Cargo to rebuild real binary (not cached dummy main)
COPY src ./src
RUN find src -type f -exec touch {} + \
    && rm -rf target/x86_64-unknown-linux-musl/release/.fingerprint/viqr* \
              target/x86_64-unknown-linux-musl/release/deps/viqr* \
              target/x86_64-unknown-linux-musl/release/viqr* \
    && RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-unknown-linux-musl

# ==============================================================================
# Stage 2: Distroless/Scratch Runtime (~7-8 MB total, non-root, zero shell)
# ==============================================================================
FROM scratch

COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/viqr-edge-vps /viqr-edge-vps

# Run as unprivileged non-root user
USER 65532:65532

ENV HOST=0.0.0.0 \
    PORT=8080 \
    CACHE_MAX_ENTRIES=4096 \
    CACHE_MAX_MB=64 \
    RATE_LIMIT_PER_MIN=60 \
    MAX_DISTINCT_ACCOUNTS=8 \
    MAX_PNG_SIZE=1200 \
    MAX_SVG_SIZE=2000 \
    TRUST_PROXY_HEADERS=true

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD ["/viqr-edge-vps", "--healthcheck"]

ENTRYPOINT ["/viqr-edge-vps"]