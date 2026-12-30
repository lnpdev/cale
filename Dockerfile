# syntax=docker/dockerfile:1

FROM oven/bun:1.5.0-slim AS web
WORKDIR /app/web
COPY web/package.json web/bun.lock web/.npmrc ./
RUN bun install --frozen-lockfile
COPY web/ ./
RUN bun run build

FROM rust:1.100-slim-trixie AS server
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY --from=web /app/web/build web/build
# The target directory is a cache mount, so the binary has to be copied out of it.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked && cp target/release/cale /usr/local/bin/cale

FROM debian:trixie-slim
# Agents reach their server over HTTPS, and the Docker CLI reaches registries.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
# Cale redeploys stacks with the Compose CLI, buildx is there for stacks that build images.
COPY --from=docker:29-cli /usr/local/bin/docker /usr/local/bin/docker
COPY --from=docker:29-cli /usr/local/libexec/docker/cli-plugins /usr/local/libexec/docker/cli-plugins
COPY --from=server /usr/local/bin/cale /usr/local/bin/cale
ENV CALE_LISTEN=0.0.0.0:4280 CALE_DATA_DIR=/data
VOLUME /data
EXPOSE 4280
ENTRYPOINT ["cale"]
CMD ["server"]
