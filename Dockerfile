# SuperBot server (botd) — build from source, run with the Claude Code harness.

FROM rust:1-bookworm AS build
WORKDIR /src
RUN apt-get update \
 && apt-get install -y --no-install-recommends python3-pil \
 && rm -rf /var/lib/apt/lists/*
COPY . .
RUN python3 make_icons.py web
ENV CARGO_BUILD_JOBS=2
RUN cargo build --release && cp target/release/botd /botd

FROM node:20-bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl git \
 && rm -rf /var/lib/apt/lists/*
RUN npm install -g @anthropic-ai/claude-code
WORKDIR /app
COPY --from=build /botd /app/botd
COPY --from=build /src/web ./web
COPY entrypoint.sh ./entrypoint.sh
RUN chmod +x /app/botd /app/entrypoint.sh && mkdir -p /app/data
CMD ["/app/entrypoint.sh"]
