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
