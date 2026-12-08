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

# 使用已編譯的 Release 執行檔直接於本機啟動（原生支援一鍵驅動 agy MCP）
serve-native:
    ./target/release/nina-sui serve --port 4173

# 於本機啟動輕量 MCP Bridge（供 Docker 版 nina-sui 一鍵呼叫本機 agy）
bridge:
    ./target/release/nina-sui bridge --port 4174

# 安裝 macOS LaunchAgent 讓本機 MCP Bridge 開機與 Docker 期間永久常駐
bridge-install:
    bash ./scripts/bridge-agent.sh install

# 檢查本機 MCP Bridge 狀態
bridge-status:
    bash ./scripts/bridge-agent.sh status

# 移除本機 MCP Bridge 自動常駐
bridge-uninstall:
    bash ./scripts/bridge-agent.sh uninstall

# 安裝 Antigravity 生命週期 Hooks
hooks-install:
    cargo run -p nina-sui-cli -- hooks install

# 檢查 Antigravity Hooks 安裝狀態
hooks-status:
    cargo run -p nina-sui-cli -- hooks status

# Docker Compose 建置與啟動（自動確保本機 MCP Bridge 一起啟動）
docker-build:
    docker compose build

docker-up:
    bash ./scripts/bridge-agent.sh ensure
    docker compose up -d --build

docker-down:
    docker compose down
