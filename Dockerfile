# ==========================================
# 階段一：前端靜態資源建置 (React + Vite)
# ==========================================
FROM node:22-alpine AS web-builder
WORKDIR /app/web

RUN corepack enable && corepack prepare pnpm@latest --activate

COPY web/package.json web/pnpm-lock.yaml* web/pnpm-workspace.yaml* ./
COPY web/tsconfig.json web/vite.config.ts web/index.html ./
COPY web/public ./public
COPY web/src ./src

RUN (pnpm install || pnpm approve-builds --all) && pnpm build

# ==========================================
# 階段二：Rust 單一執行檔編譯
# ==========================================
FROM rust:bookworm AS rust-builder
WORKDIR /app

# 嵌入階段一建置好的前端資源 (rust-embed)
COPY --from=web-builder /app/web/dist ./web/dist

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release -p nina-sui-cli

# ==========================================
# 階段三：最小化執行期映像檔
# ==========================================
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    openssh-client \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /nina-sui

# 預設 Docker 靜態同步資料目錄（可透過 docker-compose.yaml 掛載宿主机目錄覆寫）
ENV NINA_IN_DOCKER=1 \
    NINA_DATA_DIR=/data/nina-sui-data \
    NINA_DRIVE_REMOTE_FOLDER=nina-sui

RUN mkdir -p /data/nina-sui-data/zdoc \
             /data/nina-sui-data/wiki-doc \
             /data/nina-sui-data/schema \
             /data/nina-sui-data/vault \
             /nina-sui/.nina-sui

COPY --from=rust-builder /app/target/release/nina-sui /usr/local/bin/nina-sui

VOLUME ["/data/nina-sui-data"]
EXPOSE 4173

CMD ["nina-sui", "serve", "--port", "4173", "--repo", "/nina-sui"]
