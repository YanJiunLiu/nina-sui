use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "nina-sui",
    author,
    version,
    about = "Antigravity Companion — 靜態知識書本閱讀、分群管理與 Gemini 即時任務追蹤外掛網站",
    long_about = None
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// 啟動本地 Antigravity 外掛網站伺服器（或匯出純靜態網站）
    #[command(visible_alias = "visualize")]
    Serve {
        #[arg(long, default_value = "4173", help = "本地伺服器監聽 Port")]
        port: u16,

        #[arg(long, help = "匯出純靜態網站至指定資料夾，不啟動伺服器")]
        export: Option<PathBuf>,

        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,

        #[arg(
            long,
            env = "ANTIGRAVITY_HOME",
            help = "Antigravity 資料目錄（預設自動偵測 ~/.gemini/antigravity）"
        )]
        antigravity_home: Option<PathBuf>,

        #[arg(
            long,
            env = "NINA_STATIC_DIR",
            help = "自訂靜態輸出主資料夾路徑"
        )]
        static_dir: Option<PathBuf>,
    },

    /// 接收 Antigravity Hook stdin JSON 並非阻塞推送至本地 nina-sui Web Server
    HookIngest {
        #[arg(
            long,
            default_value = "http://127.0.0.1:4173",
            help = "nina-sui Web Server URL"
        )]
        url: String,

        #[arg(long, help = "專案根目錄（選填）")]
        repo: Option<PathBuf>,
    },

    /// 管理 Antigravity 生命週期 Hooks 整合（hooks.json）
    Hooks {
        #[command(subcommand)]
        action: HooksAction,
    },

    /// 啟動 nina-sui 本機 MCP Server（供 Antigravity Gemini 連動 Google Calendar / Drive）或管理 MCP 設定
    Mcp {
        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,

        #[command(subcommand)]
        action: Option<McpAction>,
    },

    /// 於本機啟動輕量 MCP Bridge，讓 Docker 容器內的 nina-sui 也能一鍵驅動本機 Antigravity CLI (agy)
    Bridge {
        #[arg(long, default_value = "4174", help = "本機 Bridge 監聽 Port（僅綁定 127.0.0.1）")]
        port: u16,

        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
pub enum McpAction {
    /// 自動寫入 ~/.gemini/config/mcp_config.json 與 ~/.gemini/antigravity/mcp_config.json 註冊 nina-sui MCP Server
    Install {
        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,
    },
    /// 檢查 nina-sui MCP Server 註冊狀態
    Status,
    /// 在已驗證的 Antigravity 環境內以純 Rust 並行執行 Google Calendar 雙向同步（單輪極速模式）
    ExecGcal {
        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,
        #[arg(long, help = "月份 YYYY-MM（預設當月）")]
        month: Option<String>,
    },
    /// 在已驗證的 Antigravity 環境內以純 Rust 並行手動上傳 zdoc 至 Google Drive（單輪極速模式）
    ExecGdrive {
        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,
        #[arg(long, help = "逗號分隔的指定 zdoc 類群（如 zdoc/A,zdoc/B）")]
        groups: Option<String>,
    },
    /// 從 Google Drive 一鍵拉取還原 zdoc 與跨電腦去敏工作區資料（新電腦快速同步）
    ExecGdriveRestore {
        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,
    },
    /// 一鍵產出並增量同步跨端知識庫 nina-sui-wiki 至 Google Drive
    ExecWikiSync {
        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,
    },
    /// 從 Google Drive 拉取遠端 Antigravity 回寫之 nina-sui-wiki/04-INBOX-UPDATES 至本地 zdoc/inbox/
    ExecWikiPullInbox {
        #[arg(long, help = "專案根目錄（預設為當前目錄）")]
        repo: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
pub enum HooksAction {
    /// 安裝 Antigravity 生命週期 Hooks（預設寫入 ~/.gemini/config/hooks.json）
    Install {
        #[arg(long, help = "寫入目前專案的 .agents/hooks.json 而非全域設定")]
        project: bool,

        #[arg(
            long,
            default_value = "http://127.0.0.1:4173",
            help = "nina-sui Web Server 接收位址"
        )]
        url: String,
    },

    /// 移除已安裝的 Antigravity Hooks
    Uninstall {
        #[arg(long, help = "自目前專案的 .agents/hooks.json 移除")]
        project: bool,
    },

    /// 檢查 Antigravity Hooks 安裝狀態
    Status {
        #[arg(long, help = "優先檢查目前專案目錄")]
        project: bool,
    },
}
