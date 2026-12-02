# nina-sui

> **Antigravity Companion — 靜態知識書本閱讀、類群管理與 Gemini 即時任務追蹤外掛網站**

`nina-sui` 採用 **React/TypeScript + Rust (`axum` + `rust-embed`) + Docker** 單一二進位架構，專注於成為 Antigravity 的輕量外掛網站：主動截取 Gemini 任務進度與靜態產出，並提供一致、專注的書本閱讀、速讀引導與類群整理體驗。

---

## 核心功能

1. **統一淺色紙感與 SVG 設計系統**：全站採用溫潤暖紙配色與統一線性 SVG 圖示，預設雙欄專注佈局（左：資料夾結構，中：書本目錄／閱讀器），並內建 3 步驟新手引導卡。
2. **資料夾分群與高互動管理**：
   - 支援預設「學習類群」、「irm_project 類群」及自訂類群（含色標管理）。
   - 支援 **拖曳歸類（Drag & Drop）**、節點 `⋯` 統一選單、**行內重新命名（`F2`）** 與安全刪除確認。
3. **書本目錄大綱（深度 1 層）**：以各靜態主資料夾作為「章（Chapter）」，直屬檔案／資料夾為第 1 層子章節，自動擷取各檔型重點摘要與關鍵標籤。
4. **依檔案類型顯示、線上編輯與速讀引導**：
   - 支援 Markdown（含 Mermaid 圖表與本文浮動大綱）、JSON 樹狀檢視、行號程式碼、CSV 篩選表格、圖片縮放、HTML 沙盒預覽、PDF 與純文字。
   - 支援「閱讀 / 編輯 / 雙欄同步」與 `Cmd/Ctrl+S` 原子存檔。
   - 內建可開關的 **速讀輔助引導**（詞首聚焦、行間光尺、單詞閃讀）與 `Aa` 紙張色調／字體設定。
5. **全域快速指令（`⌘K` / `Ctrl+K`）**：即時模糊搜尋檔名、標題與文章內文片段，並支援鍵盤快速執行操作。
6. **Antigravity 即時動態抽屜與產出連動**：
   - 頂部狀態膠囊即時顯示 Gemini 執行狀態，點擊展開滑出抽屜（支援一鍵釘選並排）與事件分類篩選。
   - 在 **Settings** 變更「Antigravity 靜態檔產出資料夾位置」後，即時熱切換資料夾樹、同步落地位置與 `.agents/rules/nina-sui-static-output.md` 規則檔。

---

## 快速開始

### 方式一：本地編譯與啟動

```bash
# 1. 建置前端並編譯單一執行檔
cd web && pnpm build && cd ..
cargo build --release -p nina-sui-cli

# 2. 啟動外掛網站（預設 http://127.0.0.1:4173）
./target/release/nina-sui serve --port 4173

# 3.（選用）安裝 Antigravity 生命週期 Hooks 主動推送進度
./target/release/nina-sui hooks install
```

### 方式二：Docker Compose 一鍵啟動

```bash
docker compose up -d --build
# 開啟瀏覽器：http://localhost:4173
```

---

## CLI 指令

| 指令 | 說明 |
| :--- | :--- |
| `nina-sui serve [--port 4173] [--repo PATH]` | 啟動外掛網站伺服器（亦相容舊別名 `visualize`） |
| `nina-sui serve --export ./dist-site` | 匯出純靜態網站 |
| `nina-sui hooks install [--project]` | 安裝 Antigravity `hooks.json` 生命週期掛鉤 |
| `nina-sui hooks status` / `uninstall` | 查詢或移除 Hooks 設定 |
| `nina-sui hook-ingest` | 供 Antigravity Hook 呼叫的非阻塞接收器 |

---

## 開發驗證

```bash
cd web && pnpm build
cargo test --workspace
```
