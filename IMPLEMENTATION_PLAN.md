nina-sui 後續模組開發工程計畫書（給 Antigravity IDE 的執行規格）
1. 專案現況與全局架構約束（Architecture Invariants）
1.1 已完成基礎設施（請直接複用，勿重寫）
crates/nina-sui-core：已實作 OKF Markdown 解析（parse_okf_markdown）、資料結構（WikiPage, PageFrontmatter, Claim, WikiGraph）及 ts-rs 自動型別匯出（輸出至 web/src/types/）。

crates/nina-sui-git：已實作跨平台 compute_source_fingerprint 與 detect_git_changes（含 .openwikiignore 過濾）。

crates/nina-sui-claims：已實作 ClaimsStore（openwiki/.claims/*.json 原子讀寫、Stale 預檢）與 reconcile_page_claims（稀疏更新協調器）。

1.2 開發硬性紅線（Strict Constraints）
語言與依賴限制：後端與 CLI 純 Rust 實作，嚴禁引入 Python、Node.js（後端執行期）、C/C++ 綁定（如 libgit2、openssl-sys，HTTP 統一使用 reqwest 搭配 rustls-tls）。

保留並內嵌 React 前端：視覺化介面保留 web/ 目錄下的 React + TypeScript 專案，透過 pnpm build 編譯至 web/dist/，並由 nina-sui-cli 使用 rust-embed 在編譯期打包進單一二進位執行檔。

型別單一真相來源：所有前後端共用的資料結構必須定義於 nina-sui-core 並掛載 #[derive(ts_rs::TS)]，禁止在 web/src/types/ 手動編寫重複介面。

確定性核心隔離：nina-sui-engine 與 nina-sui-mcp 不得依賴任何 LLM Provider SDK，確保狀態機可 100% 透過本地單元測試驗證。

2. 待開發模組清單與規格（Phase 1 收尾 ~ Phase 5）
任務一：crates/nina-sui-engine（核心狀態機與斷點續傳引擎）
職責：整合 core、git、claims，管理可中斷續傳的 Wiki 生成生命週期與失敗回滾。

持久化狀態檔：openwiki/.run.json（執行中狀態）與 openwiki/.manifest.json（已完成頁面的 Source Fingerprint 檢查點）。

核心資料結構：

RunState：包含 run_id、mode（Full / Update）、start_fingerprint、base_git_head、phase（Initialized / Planned / Generating / Finalized）、page_jobs: HashMap<String, PageJob>。

PageJob：slug、title、status（Pending / InProgress / Skipped / Complete）、snapshot（執行前的 Markdown 與 Claims 備份，用於失敗回滾）、is_quickstart: bool。

必須實作的 6 個生命週期方法（WikiEngine）：

begin(repo_root, language, force_full) -> Result<BeginReport>：

計算當前指紋與 detect_git_changes。若非 force_full、指紋未變且無 Stale Claims，回傳 is_noop: true。

若存在未完成的 openwiki/.run.json，自動進入續傳模式（將先前的 Skipped 與 InProgress 重設為 Pending）。

submit_plan(pages: Vec<PlannedPage>, defer_unplanned_claims: bool) -> Result<()>：

建立 PageJob 佇列，自動標記 quickstart.md 為保留頁面（排程優先權最低）。

next_page() -> Result<Option<PageAssignment>>：

取出下一個 Pending 任務並建立執行前快照；若所有非 quickstart.md 頁面皆已 Complete 或 Skipped，才釋出 quickstart.md（確保索引連結到的目標頁面均已存在）。

inspect_page_claims(slug: &str) -> Result<Vec<Claim>>：唯讀回傳該頁面目前所有 Claims（含 Stale 標記）。

submit_page(slug: &str, markdown: &str, decisions: SparseClaimDecision) -> Result<()>：

驗證 OKF Frontmatter 格式 → 呼叫 reconcile_page_claims 合併事實 → 寫入 openwiki/<slug> 與 .claims/ → 標記任務為 Complete。

提供 fail_or_skip_page(slug: &str)：若 Worker 失敗，利用快照還原該頁的 Markdown 與 Claims，標記為 Skipped 而不影響其他已完成頁面。

finish() -> Result<FinishReport>：

檢查無任何 Pending 任務 → 還原所有 Skipped 頁面 → 重新計算 end_fingerprint 檢查生成期間是否發生 Source Drift（若有漂移，不推進 Manifest 檢查點並標記 interrupted: true）→ 刪除 openwiki/.run.json。

任務二：crates/nina-sui-mcp（MCP Server 與宿主整合器）
職責：實作 Model Context Protocol（JSON-RPC 2.0 over stdio），讓外部 Coding Agent（Antigravity IDE、Claude Code、Cursor）可直接驅動 nina-sui-engine。

暴露的 MCP Tools（共 10 個）：

寫入生命週期（6 個）：openwiki_begin、openwiki_submit_plan、openwiki_next_page、openwiki_inspect_page_claims、openwiki_submit_page、openwiki_finish（直接映射至 WikiEngine 方法）。

唯讀檢索（4 個）：openwiki_search（基於全文檢索或關鍵字評分搜尋頁面段落）、openwiki_read（讀取完整頁面內容與 Claims）、openwiki_list_wikis、openwiki_list_workspaces。

宿主安裝器（installer.rs）：

支援透過 CLI 指令將 MCP Server 路徑與操作指引（SKILL.md）寫入對應宿主設定檔：

antigravity → ~/.gemini/antigravity-cli/skills 與 ~/.gemini/config/mcp_config.json

claude → ~/.claude/ 設定

cursor → ~/.cursor/mcp.json

任務三：web/ 前端抽離與瘦身（React Visualizer）
職責：建立獨立的 React 前端專案，專注於 Wiki 互動圖譜與 Mermaid 渲染。

目錄結構：

web/package.json：僅保留 react、react-dom、mermaid、圖譜視覺化套件（如 d3 或 react-force-graph）與 vite、typescript。移除所有 @langchain/*、ink、deepagents 後端套件。

web/vite.config.ts：設定建置輸出目錄為 web/dist，開發模式設定 /api Proxy 轉發至 [http://127.0.0.1:4173](http://127.0.0.1:4173)。

核心元件：

GraphView：消費 GET /api/wiki/graph（型別對應 web/src/types/WikiGraph.ts），渲染頁面節點與雙向引用邊線。

PageViewer：消費 GET /api/wiki/page/*slug（型別對應 WikiPage 與 Claim[]），渲染 Markdown、Mermaid 流程圖與右側 Grounded Claims 證據側邊欄。

任務四：crates/nina-sui-agent（原生獨立 LLM 執行器）
職責：當使用者不透過宿主 IDE、而是直接執行 nina-sui init / nina-sui update（如 CI 自動化排程）時，驅動外部 LLM 完成規劃與頁面撰寫。

統一模型抽象（provider.rs）：

定義 #[async_trait] pub trait LlmProvider，支援 chat_with_tools（Tool Calling）。

實作相容 OpenAI Chat Completions 格式（可透過 OPENAI_BASE_URL 支援 OpenRouter、Ollama、DeepSeek 等）與 Anthropic Messages API。

沙盒唯讀工具集（sandbox_tools.rs）：

提供給 Agent 的探索工具嚴格限制在 repo_root 範圍內（防止路徑穿越 ../）：read_file（支援行號區間）、grep_search（基於 ignore + regex）、glob_files。

並發 Worker 排程（runner.rs）：

先執行 Planner Agent 產生規劃並呼叫 engine.submit_plan。

讀取 OPENWIKI_PAGE_CONCURRENCY（預設 1，上限 8），使用 tokio::sync::Semaphore 並發啟動 Page Workers；若遇 HTTP 429 Rate Limit，自動動態將可用並發許可數減 1（最低降至 1）並重試。

任務五：crates/nina-sui-cli（主程式入口、Web Server 與 Workspace 管理）
職責：整合所有 Crates 並編譯為名為 nina-sui 的單一二進位執行檔。

CLI 子命令設計（使用 clap Derive API）：

nina-sui init / nina-sui update [--print] [--language <lang>]：執行原生文件生成（--print 為無互動 CI 輸出模式）。

nina-sui mcp：啟動 stdio MCP Server 模式。

nina-sui integrations <install|uninstall|list> <host> [--project]：管理宿主 IDE 整合。

nina-sui visualize [--port 4173] [--export <dir>]：啟動本地網頁伺服器或匯出純靜態網站。

nina-sui link / nina-sui workspace <use|current|list>：管理 ~/.openwiki/workspaces.json 多 Repo 關聯註冊表。

Embedded Web Server（axum + rust-embed）：

使用 #[derive(RustEmbed)] #[folder = "../../web/dist"] 內嵌前端靜態資源。

提供 GET /api/wiki/graph 與 GET /api/wiki/page/*slug 路由；未匹配到的前端路徑一律回傳 index.html（SPA Fallback）。

3. Antigravity IDE 執行順序與每階段驗收指令（Verification Gates）
請 Antigravity IDE 嚴格按照以下 5 個 Checkpoint 依序實作。每個階段必須通過對應的測試與編譯指令後，才能進入下一階段：
Step 1,實作 nina-sui-engine（含狀態機、斷點續傳、快照回滾、Drift 偵測）並撰寫完整單元測試。,cargo test -p nina-sui-engine 全數通過（需包含中斷續傳與失敗頁面快照還原測試）。
Step 2,實作 nina-sui-mcp（10 個 MCP 工具與宿主設定寫入器）並補上 JSON-RPC 請求/回應整合測試。,cargo test -p nina-sui-mcp 全數通過。
Step 3,初始化 web/ React 前端專案，先執行 ts-rs 匯出型別，完成圖譜與頁面檢視 UI 並打包。,cargo test -p nina-sui-core export_bindings && cd web && pnpm install && pnpm build 成功產出 web/dist/index.html。
Step 4,實作 nina-sui-agent（LLM Provider Trait、沙盒唯讀工具、並發 Worker 與 Rate Limit 降載）。,cargo test -p nina-sui-agent（使用 Mock Provider 測試多頁並發與 429 降載邏輯）。
Step 5,實作 nina-sui-cli（整合所有子命令與 rust-embed Web Server）並建立根目錄 Justfile。,cargo build --release -p nina-sui-cli 成功產出單一執行檔 target/release/nina-sui，且 nina-sui --help 與 nina-sui mcp 正常啟動。