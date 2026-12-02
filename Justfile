# nina-sui 自動化指令表 (Justfile)

default:
    @just --list

# 建置前端並編譯單一二進位 release 執行檔
build: web-build
    cargo build --release -p nina-sui-cli

# 執行全工作區 Rust 單元與整合測試
test:
    cargo test --workspace

# 建置 React + TypeScript 前端至 web/dist/
web-build:
    cd web && pnpm build

# 啟動本地 Antigravity 外掛網站 (4173 port)
serve:
    cargo run -p nina-sui-cli -- serve --port 4173

# 安裝 Antigravity 生命週期 Hooks
hooks-install:
    cargo run -p nina-sui-cli -- hooks install

# 檢查 Antigravity Hooks 安裝狀態
hooks-status:
    cargo run -p nina-sui-cli -- hooks status

# Docker Compose 建置與啟動
docker-build:
    docker compose build

docker-up:
    docker compose up -d --build

docker-down:
    docker compose down
