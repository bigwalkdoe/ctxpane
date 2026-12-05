FROM rust:1-alpine AS builder
WORKDIR /app
COPY . .
RUN cargo build --locked --release

FROM rust:1-alpine
COPY --from=builder /app/target/release/ctxpane /usr/local/bin/ctxpane
RUN adduser -D -H -u 10001 mcp
USER mcp
WORKDIR /workspace
ENV XDG_DATA_HOME=/data HOME=/data
CMD ["ctxpane", "mcp"]