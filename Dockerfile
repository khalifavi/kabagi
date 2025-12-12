# Build stage
FROM rust:1.92 as builder

WORKDIR /build

# Copy project files
COPY Cargo.toml Cargo.lock ./
COPY src ./src

# Build release binary
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    dnsmasq \
    avahi-daemon \
    libavahi-client3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy binary from builder
COPY --from=builder /build/target/release/kabagi /usr/local/bin/kabagi

# Create data directory
RUN mkdir -p /data /shared /downloads

# Expose ports
EXPOSE 6881 5353

# Default to CLI
ENTRYPOINT ["kabagi"]
CMD ["--help"]
