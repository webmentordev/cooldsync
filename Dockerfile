FROM node:22-slim AS frontend
WORKDIR /app/ui
COPY ui/package*.json ./
RUN npm ci
COPY ui/ ./
RUN npx nuxi generate

FROM rust:1-bookworm AS backend
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY --from=frontend /app/ui/.output/public ./ui/.output/public
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /data cooldsync
COPY --from=backend /app/target/release/cooldsync /usr/local/bin/cooldsync
WORKDIR /data
USER cooldsync
ENV PORT=6577
EXPOSE 6577
VOLUME /data
CMD ["cooldsync"]